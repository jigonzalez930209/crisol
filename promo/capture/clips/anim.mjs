export default async ({move,sleep}) => { await sleep(500); for (const y of [384,402,421,440,459,421,384]) { await move(853,y,450); await sleep(1100); } await move(500,300,600); await sleep(500); };
