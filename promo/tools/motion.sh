for c in shell menus toasts dialogs icons live anim surface select viewer circuit; do
 ffmpeg -v error -i assets/hq/$c.mp4 -vf "fps=10,scale=320:-1,format=gray,tblend=all_mode=difference,signalstats,metadata=print:key=lavfi.signalstats.YAVG:file=-" -f null - 2>/dev/null \
 | awk -v c=$c '/pts_time/{split($0,a,"pts_time:");t=a[2]} /YAVG/{split($0,b,"=");v=b[2]; s=(v>0.15)?"#":"."; line=line s} END{print c": "line}'
done
