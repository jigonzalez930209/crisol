export default async ({page,move,click,sleep}) => {
  await sleep(400); await click(35,27,700); await sleep(600); await move(60,60,500); await move(60,85,400); await sleep(800);
  await page.keyboard.press('Escape'); await sleep(300); await click(85,27); await sleep(1300); await page.keyboard.press('Escape');
  await move(480,120,600); await page.mouse.click(480,120,{button:'right'}); await sleep(600); await move(520,170,500); await move(520,200,400); await sleep(1200);
  await page.keyboard.press('Escape'); await sleep(400);
};
