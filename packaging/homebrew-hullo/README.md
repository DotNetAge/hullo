# homebrew-hullo

[DotNetAge/hullo](https://github.com/DotNetAge/hullo) 的 Homebrew tap，分发 `hullo` 脚手架二进制。

## 安装

```bash
brew tap DotNetAge/hullo
brew install hullo
```

## 升级

```bash
brew upgrade hullo
```

## 说明

`Formula/hullo.rb` 由 [`.github/workflows/sync.yml`](.github/workflows/sync.yml) 写入：它取
DotNetAge/hullo 里最新一个 `hullo-cli-v*` 发布中的 `hullo.rb` 资产，而那份资产由 hullo 的发布工作流
用真实产物的校验和渲染，所以版本号与四处 sha256 在源头只有一份。**不要手改 `Formula/hullo.rb`**，
下次同步会把它覆盖掉。

在第一个 `hullo-cli-v*` 发布产出之前，本 tap 里没有 formula，`brew install hullo` 会报找不到。
