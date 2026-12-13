# 贡献代码

[🇺🇸 English](../CONTRIBUTING.md) / [🇨🇳 简体中文](CONTRIBUTING.zh-CN.md) / [🇯🇵 日本語](CONTRIBUTING.ja-JP.md) / [🇰🇷 한국어](CONTRIBUTING.ko-KR.md)

1. [安装开发工具](README.zh-CN.md#构建与运行)，并从 `master` 创建工作分支。
2. 在仓库根目录运行 `mise exec -- lefthook install`，启用提交前与推送前检查。
3. 修改行为时，请同步更新相关测试与[功能文档](ARCHITECTURE.md)。翻译文案统一在各模块的 `locales/*.yml` 中维护。

## 提交前检查

在仓库根目录运行代码格式、静态分析、测试和依赖安全审计。

```sh
mise run format:check
mise run lint
mise run test
mise run audit
```

如果存在格式问题，请运行 `mise run format:write` 修复后再检查变更内容。

若只需检查文档链接与行内格式，请运行 `mise run docs:markdown-hyperlinks:lint`。在中文、日语、韩语中，如果链接后面紧接文字，请像 `[**设置**](features/settings/_index.md)中` 这样将加粗标记写在链接内部。反引号的开闭数量也需保持一致。

## 提交拉取请求

请以 `master` 分支为目标发起拉取请求，并说明变更目的与验证方式。Rorotify 将 `master` 作为单一主分支，不使用 squash 合并或合并提交，仅允许 fast-forward 合并，因此合并前请将分支变基到最新的 `master` 以保持线性历史。推送新提交后会重新触发 CI，需等待最新提交通过全部检查后才能批准合并。

如需为旧版本发布热修复，也请先在 `master` 上修复；维护者会将修复提交 `cherry-pick` 到 `release/*` 维护分支并发布补丁标签，`release/*` 不会合并回 `master`。
