# AGENTS.md

本文件是 AI 编程助手在本仓库工作的规则，动手前先读完。

## 项目概述

<!-- 一句话说清这个项目是什么、给谁用、技术栈是什么 -->

## 常用命令

- 因为我们目前的技术栈是 NSH，所以优先用 NSH 的命令，而不是 cargo

## 代码规范

<!-- 语言与框架约定、目录结构、命名、禁止事项 -->

## Commit 规范

格式：`<type>(<scope>): <subject>`，如 `feat(auth): add email code login`

- 标题一行英文，祈使句，首字母小写，结尾不加句号
- 标题瞄准 50 字符，封顶 72（超过会被 GitHub 截断），前缀也算字符数
- scope 可选，写模块名；破坏性变更在冒号前加 `!`，如 `feat(api)!: drop v1 endpoints`
- type 取值：`feat` 新功能 / `fix` 修 bug / `docs` 文档 / `refactor` 重构 / `perf` 性能 / `test` 测试 / `build` 构建与依赖 / `ci` CI 配置 / `chore` 杂务 / `style` 格式 / `revert` 回滚
- body 默认不写；只在解释「为什么」（取舍、绕弯的坑、迁移说明）时写，与标题空一行，每行 ≤72 字符，不复述 diff
- footer 按需：`BREAKING CHANGE: <说明>`、`Closes #123`、`Co-Authored-By: <name> <email>`
- 一次 commit 只做一件事；标题塞不进 50 字符通常是做了两件事，拆开
- 标题写净结果：实现了什么、解决了什么；不写中间过程（自己造的 bug 又改掉不进标题）
- 禁止废话标题：`update`、`fix bug`、`wip`、`misc changes`

## 注意事项

<!-- 容易踩的坑、不能动的文件、环境变量、部署方式等 -->
- 注释一般用中文
- 非必要，lib.rs 里面不写逻辑
- 正常改动代码没必要跑 check 和 test，只有在 commit 的时候才需要跑 nsh check 和 nsh test
- 一个任务（比如 install、check、test 这种任务）如果执行时间过长，就检查一下是不是哪里出问题卡住了，而不是一直等，要设置一个超时时间，当然超时时间设置长一点可以
