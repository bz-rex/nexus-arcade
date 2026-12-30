# 🎮 NEXUS ARCADE — 個人 AI 輔助開發遊戲實驗集

> ⚠️ **重要聲明（IMPORTANT NOTICE）**  
> 本儲存庫（Repository）內所有程式碼、網頁遊戲、美術包裝與互動功能，皆為作者個人進行 **AI 輔助程式開發（AI-Assisted Coding）之學習與技術練習作品**。  
> **保留所有權利（All Rights Reserved）——嚴禁未經授權之任何形式重製、轉載、再散布（No Redistribution），並全面禁止任何營利或商業用途（No Commercial Use）。**

---

## 📌 專案說明

**NEXUS ARCADE** 是個人探索單檔 HTML5 遊戲架構、前端互動設計、WebRTC 零伺服器連線與 WebAssembly 模擬整合的實驗作品集，收錄 28 項精選入口（含 3 合 1 瑪利歐系列合輯），涵蓋：

- **🌐 多人連線專區（2 款）**：《寶島大富翁 Online》、《正宗台灣十六張麻將 Online》（純前端 WebRTC P2P／Port 443 穿透、即時聊天室與手機適配）
- **🎯 單機精選專區（14 款）**：《寶島大富翁 經典版》、《24H 像素便利商店》、《正宗台灣十六張麻將》、《殭屍踩地雷：一段末日戀曲》、《晚安！夢遊先生》、《2D 巡迴馬戲團》、《香香天蠶變：韓援應援團》、《勞資蜀道山!》、《潮光育苗所》、《果凍消消樂》、《百戰小旅鼠》、《麻吉四川省》、《果凍合合樂》、《果凍 2048》
- **🕹 懷舊街機專區（12 項）**：《麻雀學園》、《麻雀學園 2》、《怒首領蜂》、《吞食天地 II 赤壁之戰》、《越南大戰 X》、《黃金之星》、《大魔界村》、《泡泡龍（支援 WebRTC 雙打連線實驗）》、《滿貫大亨》、《超級瑪利歐兄弟 系列合輯（FC 初代／FC 三代／NDS 新超級瑪利歐兄弟）》、《電動間 賽馬機 HORSE RACING（原版 APK 移植全景版）》、《土星轟炸超人 Saturn Bomberman（原版精靈＋CD 配樂 5 大世界／8P 亂鬥／WebRTC 連線版）》

### 技術練習主題
- 零後端單一 HTML 封裝與離線快取（`localStorage` / `IndexedDB` + Gzip 壓縮存檔）
- WebRTC P2P（DataChannel / MediaStream 60FPS 串流）與 Port 443 防火牆備援穿透
- 手機端多點觸控虛擬搖桿、防卡鍵設計、`100dvh` 視窗鎖定與 USB／藍牙手把自訂改鍵
- AI 協作除錯、自動化瀏覽器端到端驗證與效能調校

---

## 🔒 授權條款與使用限制（License & Terms of Use）

### **All Rights Reserved（保留所有權利｜非開源授權）**

本儲存庫依照 GitHub 預設著作權保護標準（No License / All Rights Reserved），**不授予任何開源授權**，僅允許訪客依 GitHub 服務條款於本頁面線上瀏覽與個人學習觀摩。未經作者本人事前書面許可，嚴禁從事下列行為：

1. **禁止散布與轉載（No Redistribution）**：不得將本儲存庫內任何原始碼、單檔 HTML、資源檔案或編譯產物複製、重新打包、二次託管、鏡像上傳或以任何管道對外散布。
2. **禁止營利與商業使用（No Commercial Use）**：不得用於任何直接或間接營利行為，包括但不限於商業網站嵌入、廣告變現、付費販售、收費課程教材、企業內部商用產品或商業推廣活動。
3. **禁止未授權改作發布（No Unauthorized Derivatives）**：不得修改本專案內容後對外重新發布或宣稱為自身作品。

> *Copyright © 2026 bz-rex. All Rights Reserved. Personal AI Practice Works Only — Strictly No Redistribution and No Commercial Use.*

---

## ⚖️ 第三方著作權與懷舊技術實驗免責聲明

- 本儲存庫中「懷舊街機專區」之測試封裝僅為個人研究 WebAssembly（EmulatorJS / libretro 核心）、行動裝置觸控操作與 WebRTC 遠端串流技術所做之實驗，**絕不作任何商業營利、販售或公開分發用途**。
- 所有經典街機與主機遊戲相關之原商標、角色、音樂、圖像與軟體著作權均完全歸屬於各原版權所有公司（包含但不限於 Nintendo、Taito、Capcom、SNK、Cave、Nichibutsu、IGS 等）。
- 本專案所使用之開源前端框架／模擬器執行環境（如 EmulatorJS 等）皆遵循其原有授權條款。
- 如任何權利人認為本練習儲存庫內容涉及侵權疑慮，請透過 GitHub Issue 或聯繫作者，收到通知後將立即移除相關檔案。
