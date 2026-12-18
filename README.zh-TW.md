<p align="center">
  <img src="assets/lanque-logo.png" alt="lanque logo" width="180" />
</p>

<h1 align="center">lanque（台灣藍鵲）</h1>

<p align="center">
  <strong>以 Rust (pgrx) 打造的 PostgreSQL 營業日曆、SLA 工時與 <code>tstzrange[]</code> 時間區間集合代數擴充</strong>
</p>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="https://bunko666-cloud.github.io/projects/">開源專案總覽</a> ·
  <a href="LICENSE">Apache-2.0</a>
</p>

---

**`lanque`（台灣藍鵲）** 是一個零 SPI、全數標記 `IMMUTABLE PARALLEL SAFE` 的 PostgreSQL 19 擴充，提供 **17 個函式** 涵蓋三大企業日常痛點：

1. **營業日曆（8 個函式）**：內建 2024–2027 台灣國定假日與週六補班日，支援營業日判斷、加減營業日、區間營業日數、下個營業日、月底營業日與營業日序列。
2. **SLA 工時引擎（4 個函式）**：支援自訂上下班時段、可選午休扣除、自訂假日／補班日與任意 IANA 時區（對 `Asia/Taipei`、`UTC`、`Asia/Tokyo` 等固定偏移時區走 `O(1)` 整數快速路徑），直接算出精確工作分鐘數、SLA 到期時間與逾時分鐘數。
3. **`tstzrange[]` 掃描線集合代數（5 個函式）**：區間合併（merge）、差集（subtract）、空窗偵測（gaps）、聯集總秒數與兩組區間重疊總秒數。

## 驗證與單核基準測試

於 Rocky Linux 10.3 (`x86_64`)、PostgreSQL 19.0、Rust `1.100.1`、`pgrx 0.19.5`、`max_parallel_workers_per_gather = 0`、5 次中位數實測：

- **Python Oracle 驗證**：**356 / 356 全部通過**，0 失敗，`max_abs_err = 0.000e+00`。

| 測試項目 | `lanque` (ms) | Pure SQL (ms) | 加速倍數 | Checksum |
|---|---:|---:|---:|:---:|
| Q1 兩日之間營業日數（5 萬組不重複日期，含台灣假日與補班日） | **18.90** | 873.32 | **46.22×** | EXACT |
| Q2 SLA 工作分鐘數（5 萬筆獨立工單，含午休與台灣連假） | **21.58** | 211.24 | **9.79×** | EXACT |
| Q3 區間合併與總秒數（2 萬列 × 12 區間） | **22.20** | 22.90 | **1.03×** | EXACT |
| Q4 兩組區間重疊總秒數（2 萬列 × 12×12 區間） | **39.45** | 57.89 | **1.47×** | EXACT |

## 0.1.1 變更：無限日期／時間戳輸入

從 0.1.1 起，純量 `date` / `timestamptz` 參數若為 `infinity` 或 `-infinity`，會直接回報錯誤
（SQLSTATE `22008`，例如 `lanque_next_business_day: infinite date is not supported (argument "d")`）。
`holidays` / `makeup_days` 陣列中的無限日期也一樣。0.1.0 把這些值當成一般內部整數處理，可能回傳溢位或無意義的結果，
`lanque_business_days_series(..., 'infinity')` 甚至可能耗盡記憶體。

選擇報錯的理由：無限的日期沒有星期幾，也沒有營業日數，任何數值答案都是任意的；明確報錯比悄悄回傳錯誤結果安全。

區間函式的 `tstzrange` 參數若是無界端點，仍然支援，因為在區間裡「無限」代表「沒有邊界」。

從 0.1.0 升級：`ALTER EXTENSION lanque UPDATE TO '0.1.1';`。詳見 [CHANGELOG.md](CHANGELOG.md)。

## 0.1.2 變更：NULL 參數的錯誤

從 0.1.2 起，不允許為 NULL 的參數若傳入 NULL，會回報 SQLSTATE `22004`（`null_value_not_allowed`），
訊息格式為 `<函式名稱>: argument "<參數名稱>" must not be NULL`，例如：

```sql
SELECT lanque_is_business_day(NULL);
-- ERROR:  lanque_is_business_day: argument "d" must not be NULL
```

0.1.2 之前的錯誤是 `XX000: argument N must not be null`。`holidays` / `makeup_days` 傳 NULL 仍視為空陣列；
STRICT 函式（`lanque_tw_holidays`、`lanque_tw_makeup_days`、區間函式）傳 NULL 仍回傳 NULL。
可攜版 `lanque_portable` 0.1.2 回報相同的 SQLSTATE 與訊息。

從 0.1.1 升級：`ALTER EXTENSION lanque UPDATE TO '0.1.2';`。詳見 [CHANGELOG.md](CHANGELOG.md)。

## 授權條款

Apache License 2.0，詳見 [LICENSE](LICENSE)。
