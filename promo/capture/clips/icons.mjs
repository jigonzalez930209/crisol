export default async ({click,sleep,key,type,move}) => {
  await sleep(400); await click(125,31,600); await key('Control+A'); await key('Backspace'); await sleep(900);
  await type('chart',140); await sleep(1300); await key('Control+A'); await type('arrow',140); await sleep(1300); await move(400,300,700); await sleep(800);
};
