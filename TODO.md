# 待辦事項

## 未完成

#### V2Better 玩法

第二代玩法

- [ ] 房間
  - [ ] 客戶端
  - [ ] 伺服器
- [ ] 玩家操作
  - [ ] 桌面客戶端 (cdesktop)
    - [x] 拿牌
    - [ ] 吃
    - [ ] 碰
    - [ ] 明槓
    - [ ] 暗槓
  - [ ] 桌面伺服器 (sdesktop)
    - [x] 拿牌
    - [x] 吃
    - [x] 碰
    - [x] 明槓
    - [ ] 暗槓

#### V3Private 玩法

第三代玩法

- [ ] 資料傳輸加密
  - [ ] 伺服器
  - [ ] 客戶端
- [ ] 資料超時檢查 (資料帶時間)
  - [ ] 伺服器
  - [ ] 客戶端
- [ ] 伺服主遊戲暫停
  - [ ] 伺服器
  - [ ] 客戶端
- [ ] 胡牌（伺服器驗證）
  - [ ] 伺服器
  - [ ] 客戶端

##### BONUS

- [ ] OpenPGP 簽名
  - [ ] 伺服器
  - [ ] 客戶端

#### pmj-client-core

- [x] 連接伺服器
- [x] 接收房間訊息
- [ ] 發送房間訊息
- [ ] 接收遊戲訊息
- [ ] 發送遊戲訊息
- [ ] 脫離 V2Better 玩法的抽象

#### pmj-server-tui

總端中的客戶端

#### pmj-client-cross

- [ ] 可編譯
- [ ] 首頁
- [ ] 連接
- [ ] 動畫
- [ ] 玩家操作

#### CI 加入 cargo-vet 檢查

#### 客戶端遊戲中退出向玩家確認

#### 客戶端遊戲中退出向伺服器傳送訊息

#### 伺服器GUI顯示遊戲狀態

- [ ] 玩家
  - [ ] ID
  - [ ] IP
  - [ ] 手牌
- [ ] 回合
- [ ] 遊戲訊息
- [ ] 房間訊息

#### pmj-desktop-installer

iced-GUI + ratatui-TUI + clap-CLI

- [x] GUI
- [ ] TUI
- [ ] CLI

#### pmj-desktop-uninstaller

iced-GUI + ratatui-TUI + clap-CLI

- [ ] GUI
- [ ] TUI
- [ ] CLI

#### 網頁-下載

- [ ] 下載歷史檔案
- [ ] 下載頁面

#### Linux 打包格式

- [ ] deb
- [ ] rpm
- [ ] appimage
- [ ] flatpak
- [ ] pacman

#### mise 管理工具版本

#### i18n/l10n

try fluent?

#### Improve Documents

Maybe add some json schemes? structs intro?

---

## 已完成

#### mr.py

- [x] 不重複檢查
