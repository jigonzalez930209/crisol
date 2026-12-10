import puppeteer from 'puppeteer-core';
const scenes = process.argv.slice(2);
const b = await puppeteer.launch({executablePath:'/usr/bin/google-chrome', headless:true, args:['--enable-gpu','--ignore-gpu-blocklist','--use-angle=gl-egl']});
for (const s of scenes) {
  const p = await b.newPage(); await p.setViewport({width:960,height:540,deviceScaleFactor:1});
  const url = s.startsWith('circuit') ? 'http://127.0.0.1:8765/demo/circuit/' : `http://127.0.0.1:8765/demo/?scene=${s}&theme=github-dark`;
  await p.goto(url,{waitUntil:'networkidle0'}); await new Promise(r=>setTimeout(r,3500));
  await p.screenshot({path:`shot-${s}.png`}); await p.close();
}
await b.close();
