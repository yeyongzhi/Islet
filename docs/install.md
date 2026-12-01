# 安装说明

## 前置条件

- Windows 10 及以上（x64）
- Beta 安装需要 Windows x64；从源码开发需要 Node.js（含 pnpm）与 Rust 工具链（含 MSVC）

## 下载安装包

Beta 通过 GitHub Release 提供 Windows x64 NSIS 安装程序：

- [查看 Beta 发布及下载安装包](https://github.com/yeyongzhi/Islet/releases)

::: tip 当前状态
这是 Beta 预发布版本，尚非正式稳定版。遇到问题请通过 GitHub Issues 反馈。
:::

## 从源码运行

```bash
# 克隆仓库后，在项目根目录执行
pnpm install
pnpm exec tauri dev
```

## 构建 Windows 安装包

```bash
pnpm exec tauri build
```

产物位于 `src-tauri/target/release/bundle/nsis/`。

## 首次启动

首次启动后，灵岛显示在屏幕边缘；悬停展开后，可从右上角菜单打开设置或退出，也可通过系统托盘操作。已保存的位置和外观设置会影响后续启动。
