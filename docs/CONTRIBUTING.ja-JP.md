# コードの貢献

[🇺🇸 English](../CONTRIBUTING.md) / [🇨🇳 简体中文](CONTRIBUTING.zh-CN.md) / [🇯🇵 日本語](CONTRIBUTING.ja-JP.md) / [🇰🇷 한국어](CONTRIBUTING.ko-KR.md)

1. [開発ツールをインストール](README.ja-JP.md#ビルドと実行)し、`master` から作業ブランチを作成します。
2. リポジトリのルートで `mise exec -- lefthook install` を実行し、コミット前とプッシュ前の検証を有効にします。
3. 動作を変更する場合は、関連テストと[機能ドキュメント](ARCHITECTURE.md)もあわせて更新します。翻訳文言は各モジュールの `locales/*.yml` で管理します。

## 提出前の検証

リポジトリのルートで、コードフォーマット、静的解析、テスト、依存関係の監査を実行します。

```sh
mise run format:check
mise run lint
mise run test
mise run audit
```

フォーマットエラーは `mise run format:write` で修正したあと、差分を確認します。

ドキュメントのリンクとインライン書式だけを検証するには `mise run docs:markdown-hyperlinks:lint` を実行します。中国語・日本語・韓国語でリンクの直後に文字が続く場合は、`[**設定**](features/settings/_index.md)を`のようにリンクの内側で強調してください。バッククォートは開始側と終了側の個数を揃えます。

## プルリクエストの提出

`master` ブランチ宛てにプルリクエストを作成し、変更の目的と検証方法を記載してください。Rorotify は `master` を単一のメインブランチとし、squash マージやマージコミットを使わず fast-forward のみでマージするため、最新の `master` にリベースして線形履歴を維持してください。新しいコミットをプッシュすると CI が再実行され、最新のコミットが検証を通過したあとに承認できます。

旧リリース向けのホットフィックスが必要な場合も、まず `master` で修正します。メンテナーがそのコミットを `release/*` メンテナンスブランチへ `cherry-pick` してパッチタグを公開し、`release/*` は `master` へマージバックしません。
