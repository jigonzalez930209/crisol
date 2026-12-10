export default async ({click,sleep,key,type}) => {
  await sleep(400); await click(156,30,700); await sleep(1500); await key('Escape'); await sleep(400);
  await click(260,30,600); await sleep(600); await key('Control+A'); await type('chart.png',80); await sleep(800); await key('Escape'); await sleep(400);
  await click(367,30,600); await sleep(2800); await key('Escape'); await sleep(400);
  await click(579,30,600); await sleep(500); await type('theme',110); await sleep(1500); await key('Escape'); await sleep(300);
};
