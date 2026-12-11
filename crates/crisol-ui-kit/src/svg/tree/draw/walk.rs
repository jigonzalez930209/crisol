//! The walk over a tree that measures what drawing it costs.

use usvg::Transform;

use super::*;

impl Walk {
    pub(super) fn nodes(&mut self, nodes: &[usvg::Node], ts: Transform, cx: Cx) -> Result<Profile, Refusal> {
        let mut profile = Profile::default();
        for n in nodes {
            profile = profile.max(self.node(n, ts, cx)?);
        }
        Ok(profile)
    }

    // The recursion through plain groups is the deep one (usvg allows 1,000+ levels), so only small
    // functions sit on it; everything with many locals is kept off it with `inline(never)`.
    pub(super) fn node(&mut self, node: &usvg::Node, ts: Transform, cx: Cx) -> Result<Profile, Refusal> {
        self.visited += 1;
        if self.visited > MAX_NODES {
            return Err(Refusal {
                complex: true,
                memory: false,
                message: format!("the drawing has more than {MAX_NODES} elements to check"),
            });
        }
        match node {
            usvg::Node::Group(g) if !g.should_isolate() => self.plain(g, ts, cx),
            usvg::Node::Group(g) => self.group(g, ts, cx),
            usvg::Node::Text(t) => self.group(t.flattened(), ts, cx),
            usvg::Node::Path(p) => self.path(p, ts, cx),
            usvg::Node::Image(image) => self.image(image, ts, cx),
        }
    }

    /// A plain group is no layer.
    pub(super) fn plain(&mut self, g: &usvg::Group, ts: Transform, cx: Cx) -> Result<Profile, Refusal> {
        if cx.nest >= MAX_NEST {
            return Err(limit("groups are nested too deeply", MAX_NEST));
        }
        let inside = self.nodes(
            g.children(),
            ts.pre_concat(g.transform()),
            Cx {
                nest: cx.nest + 1,
                ..cx
            },
        )?;
        Ok(inside.under(0.0, [0, 0, 0, 1]))
    }

    #[inline(never)]
    pub(super) fn path(&mut self, p: &usvg::Path, ts: Transform, cx: Cx) -> Result<Profile, Refusal> {
        let mut profile = Profile::default();
        if !p.is_visible() {
            return Ok(profile);
        }
        for paint in p
            .fill()
            .map(|f| f.paint())
            .into_iter()
            .chain(p.stroke().map(|s| s.paint()))
        {
            if let usvg::Paint::Pattern(pattern) = paint {
                profile = profile.max(self.pattern(pattern, ts, cx)?);
            }
        }
        Ok(profile)
    }

    /// resvg draws an embedded SVG on a pixmap the size of the current one, with its own 5 × 5 clamp.
    #[inline(never)]
    pub(super) fn image(&mut self, image: &usvg::Image, ts: Transform, cx: Cx) -> Result<Profile, Refusal> {
        let usvg::ImageKind::SVG(tree) = image.kind() else {
            return Ok(Profile::default());
        };
        if cx.images >= MAX_IMAGE_DEPTH {
            return Err(limit("embedded SVG images are nested too deeply", MAX_IMAGE_DEPTH));
        }
        let bytes = cx.layer * 4.0;
        self.need(cx.live + bytes, || "an embedded SVG image".to_string())?;
        let nested = Cx {
            live: cx.live + bytes,
            cap: 25.0 * cx.layer,
            depth: cx.depth + 1,
            images: cx.images + 1,
            nest: cx.nest + 1,
            ..cx
        };
        deeper(nested)?;
        let inside = self.nodes(tree.root().children(), ts, nested)?;
        Ok(Profile {
            extra: bytes,
            ..Profile::default()
        }
        .max(inside.under(bytes, [1, 0, 1, 1])))
    }

    /// Walk a definition shared by reference (pattern, mask, filter image) once per transform and
    /// size; a repeat only re-checks its profile where it is used now.
    pub(super) fn shared(
        &mut self,
        key: Key,
        cx: Cx,
        walk: impl FnOnce(&mut Self) -> Result<Profile, Refusal>,
    ) -> Result<Profile, Refusal> {
        let Some(p) = self.shared.get(&key).copied() else {
            let p = walk(self)?;
            self.shared.insert(key, p);
            return Ok(p);
        };
        self.need(cx.live + p.extra, || "a shared definition used here".to_string())?;
        if cx.depth + p.depth > MAX_DEPTH {
            return Err(limit("layers are nested too deeply", MAX_DEPTH));
        }
        if cx.patterns + p.patterns > MAX_PATTERN_DEPTH {
            return Err(limit("patterns are nested too deeply", MAX_PATTERN_DEPTH));
        }
        if cx.images + p.images > MAX_IMAGE_DEPTH {
            return Err(limit("embedded SVG images are nested too deeply", MAX_IMAGE_DEPTH));
        }
        if cx.nest + p.nest > MAX_NEST {
            return Err(limit("groups are nested too deeply", MAX_NEST));
        }
        Ok(p)
    }

    #[inline(never)]
    pub(super) fn group(&mut self, g: &usvg::Group, ts: Transform, cx: Cx) -> Result<Profile, Refusal> {
        if !g.should_isolate() {
            return self.plain(g, ts, cx);
        }
        let ts = ts.pre_concat(g.transform());
        if cx.nest >= MAX_NEST {
            return Err(limit("groups are nested too deeply", MAX_NEST));
        }
        let Some(bb) = g.layer_bounding_box().transform(ts) else {
            return Ok(Profile::default());
        };
        let own = px((f64::from(bb.width()).ceil() + 4.0) * (f64::from(bb.height()).ceil() + 4.0)).min(cx.cap);
        let inner = Cx {
            live: cx.live + own * 4.0,
            layer: own,
            depth: cx.depth + 1,
            nest: cx.nest + 1,
            ..cx
        };
        deeper(inner)?;
        // Filter, clip and mask are applied one after another; each needs its own extra buffers
        // beside the group's layer. A clip or mask link is a 4 B/px pixmap and a 1 B/px mask.
        let clip = g.clip_path().map_or(Ok(0), |c| self.clip_links(c, 0))?;
        let mask = g.mask().map_or(Ok(0), |m| self.mask_links(m, 0))?;
        let links = clip.max(mask);
        let layers = own * 4.0 + own * 5.0 * links as f64;
        self.need(cx.live + layers, || {
            format!("a group with {links} clip or mask layers of {} px", own as u64)
        })?;
        let mut profile = Profile {
            extra: layers,
            ..Profile::default()
        };
        for filter in g.filters() {
            profile = profile.max(self.filter(filter, ts, cx, own)?);
        }
        let mut mask_ref = g.mask();
        let mut link = 1.0;
        while let Some(mask) = mask_ref {
            // The mask content is drawn while this and every earlier link's pixmap and mask are alive.
            let bytes = own * 4.0 + own * 5.0 * link;
            let content = Cx {
                live: cx.live + bytes,
                ..inner
            };
            let inside = self.shared(key(std::ptr::from_ref(mask) as usize, ts, content), content, |w| {
                w.nodes(mask.root().children(), ts, content)
            })?;
            profile = profile.max(inside.under(bytes, [1, 0, 0, 1]));
            mask_ref = mask.mask();
            link += 1.0;
        }
        let inside = self.nodes(g.children(), ts, inner)?;
        Ok(profile.max(inside.under(own * 4.0, [1, 0, 0, 1])))
    }

    /// Layers a clip-path keeps alive: its own, the deepest clip child with a clip-path of its own,
    /// or the next link of the chain, whichever is deepest. Nothing is walked twice.
    pub(super) fn clip_links(&mut self, clip: &usvg::ClipPath, depth: usize) -> Result<usize, Refusal> {
        let key = std::ptr::from_ref(clip) as usize;
        if let Some(n) = self.clips.get(&key) {
            return Ok(*n);
        }
        let too_long = || limit("clip-paths are chained or nested too deeply", MAX_LINKS);
        if depth >= MAX_LINKS {
            return Err(too_long());
        }
        let inside = self.clip_children(clip.root(), depth + 1)?;
        let next = clip.clip_path().map_or(Ok(0), |c| self.clip_links(c, depth + 1))?;
        let n = 1 + inside.max(next);
        if n > MAX_LINKS {
            return Err(too_long());
        }
        self.clips.insert(key, n);
        Ok(n)
    }

    /// resvg's `clip_group`: a clip child with its own clip-path is drawn on a layer of its own,
    /// kept while its descendants are drawn and its clip is applied.
    pub(super) fn clip_children(&mut self, group: &usvg::Group, depth: usize) -> Result<usize, Refusal> {
        let mut deepest = 0;
        for child in group.children() {
            let inner = match child {
                usvg::Node::Group(g) => {
                    let inside = self.clip_children(g, depth + usize::from(g.clip_path().is_some()))?;
                    match g.clip_path() {
                        Some(c) => 1 + inside.max(self.clip_links(c, depth + 1)?),
                        None => inside,
                    }
                }
                usvg::Node::Text(t) => self.clip_children(t.flattened(), depth)?,
                _ => 0,
            };
            if inner + depth > MAX_LINKS {
                return Err(limit("clip-paths are chained or nested too deeply", MAX_LINKS));
            }
            deepest = deepest.max(inner);
        }
        Ok(deepest)
    }

    /// Layers a mask chain keeps alive: a mask pixmap per link while the next is applied.
    pub(super) fn mask_links(&mut self, mask: &usvg::Mask, depth: usize) -> Result<usize, Refusal> {
        let key = std::ptr::from_ref(mask) as usize;
        if let Some(n) = self.masks.get(&key) {
            return Ok(*n);
        }
        if depth >= MAX_LINKS {
            return Err(limit("masks are chained too deeply", MAX_LINKS));
        }
        let n = 1 + mask.mask().map_or(Ok(0), |m| self.mask_links(m, depth + 1))?;
        // A cached tail can make the chain longer than `depth` shows; the cap is on the whole chain.
        if n > MAX_LINKS {
            return Err(limit("masks are chained too deeply", MAX_LINKS));
        }
        self.masks.insert(key, n);
        Ok(n)
    }

    /// A filter keeps a result per primitive, each as large as the filter region or the layer it
    /// filters, whichever is larger (usvg makes the layer the union of all of a group's filter
    /// regions, and `SourceGraphic` clones the whole layer). `own` is the size of that layer.
    pub(super) fn filter(
        &mut self,
        f: &usvg::filter::Filter,
        ts: Transform,
        cx: Cx,
        own: f64,
    ) -> Result<Profile, Refusal> {
        use usvg::filter::Kind;
        let prims = f.primitives().len();
        if prims > MAX_PRIMITIVES {
            return Err(limit("a filter has too many primitives", MAX_PRIMITIVES));
        }
        let Some(region) = f.rect().transform(ts) else {
            return Ok(Profile::default());
        };
        let region = px(f64::from(region.width()).ceil() * f64::from(region.height()).ceil());
        let slot = region.max(own) * 4.0;
        // Buffers a primitive allocates beside its result (resvg 0.45.1 `filter/`): a blur works
        // on one copy, an IIR blur (sigma under 2 after scaling) also on f64 scratch; blend,
        // composite and displacement map convert two inputs; a drop shadow holds the input, its
        // blur, the shadow and the result.
        let (sx, sy) = ts.get_scale();
        let transient = |kind: &Kind| match kind {
            Kind::GaussianBlur(b) if b.std_dev_x().get() * sx >= 2.0 || b.std_dev_y().get() * sy >= 2.0 => 1.0,
            Kind::GaussianBlur(_) => 2.0,
            Kind::Blend(_) | Kind::Composite(_) | Kind::DisplacementMap(_) => 2.0,
            // A tile of the source graphic converts and tiles two copies.
            Kind::Tile(t) if matches!(t.input(), usvg::filter::Input::SourceGraphic) => 2.0,
            Kind::DropShadow(_) => 4.0,
            _ => 1.0,
        };
        let most = f.primitives().iter().map(|p| transient(p.kind())).fold(0.0, f64::max);
        let extra = own * 4.0 + slot * (prims as f64 + most);
        self.need(cx.live + extra, || {
            format!(
                "a filter with {prims} primitives over a region of {} px",
                region.min(1e18) as u64
            )
        })?;
        let mut profile = Profile {
            extra,
            ..Profile::default()
        };
        for (i, primitive) in f.primitives().iter().enumerate() {
            if let Kind::Image(fe) = primitive.kind() {
                // What an feImage draws sees the results kept so far.
                let bytes = own * 4.0 + slot * (i + 1) as f64;
                let (sx, sy) = ts.get_scale();
                let scaled = Transform::from_scale(sx, sy);
                let nested = Cx {
                    live: cx.live + bytes,
                    layer: region,
                    cap: region,
                    depth: cx.depth + 1,
                    nest: cx.nest + 1,
                    ..cx
                };
                deeper(nested)?;
                let inside = self.shared(key(std::ptr::from_ref(fe) as usize, scaled, nested), nested, |w| {
                    w.nodes(fe.root().children(), scaled, nested)
                })?;
                profile = profile.max(inside.under(bytes, [1, 0, 0, 1]));
            }
        }
        Ok(profile)
    }

    /// A pattern tile is `width × height × scale` pixels, whatever the target.
    pub(super) fn pattern(&mut self, pattern: &usvg::Pattern, ts: Transform, cx: Cx) -> Result<Profile, Refusal> {
        let (sx, sy) = ts.pre_concat(pattern.transform()).get_scale();
        let rect = pattern.rect();
        let (tw, th) = (
            f64::from(rect.width() * sx).round(),
            f64::from(rect.height() * sy).round(),
        );
        // resvg draws no tile smaller than a pixel (or not a number).
        if !(tw >= 1.0 && th >= 1.0) {
            return Ok(Profile::default());
        }
        let tile = tw * th;
        let bytes = tile * 4.0;
        self.need(cx.live + bytes, || format!("a pattern tile of {tw} × {th} px"))?;
        if cx.patterns >= MAX_PATTERN_DEPTH {
            return Err(limit("patterns are nested too deeply", MAX_PATTERN_DEPTH));
        }
        let nested = Cx {
            live: cx.live + bytes,
            layer: tile,
            depth: cx.depth + 1,
            patterns: cx.patterns + 1,
            nest: cx.nest + 1,
            ..cx
        };
        deeper(nested)?;
        let inner_ts = Transform::from_scale(sx, sy);
        let inside = self.shared(
            key(std::ptr::from_ref(pattern) as usize, inner_ts, nested),
            nested,
            |w| w.nodes(pattern.root().children(), inner_ts, nested),
        )?;
        Ok(Profile {
            extra: bytes,
            ..Profile::default()
        }
        .max(inside.under(bytes, [1, 1, 0, 1])))
    }
}
