export default async ({click,sleep,move}) => {
  await sleep(400); for (const x of [60,156,253,349]) { await click(x,49,500); await sleep(450); }
  await sleep(600); await click(223,113,600); await sleep(1200); await click(92,113,600); await sleep(2600); await move(700,300,700); await sleep(600);
};
