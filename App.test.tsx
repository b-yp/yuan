import { expect, open, test } from "nsh/test";

test("renders launcher search input and accepts filter text", async () => {
  const app = await open(".");
  await app.waitFor("text:输入应用、文件夹、文件或链接筛选...");
  await app.type("text:输入应用、文件夹、文件或链接筛选...", "nonexistent_app_xyz");
  await app.waitFor("未找到匹配的应用");
  expect(app.texts()).toContain("未找到匹配的应用");
});
