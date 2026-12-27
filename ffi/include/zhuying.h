// 注英核心的 C 介面（Mac 外殼用）。字串都是 UTF-8、以 NUL 結尾。
#ifndef ZHUYING_H
#define ZHUYING_H

#include <stdbool.h>
#include <stdint.h>

typedef struct ZYEngine ZYEngine;
typedef struct ZYSession ZYSession;

// 按鍵種類；ZY_KEY_CHAR 的字元另外用 ch 傳。
enum {
    ZY_KEY_CHAR,
    ZY_KEY_ENTER,
    ZY_KEY_TAB,
    ZY_KEY_BACKSPACE,
    ZY_KEY_DELETE,
    ZY_KEY_ESCAPE,
    ZY_KEY_LEFT,
    ZY_KEY_RIGHT,
    ZY_KEY_UP,
    ZY_KEY_DOWN,
    ZY_KEY_HOME,
    ZY_KEY_END,
    ZY_KEY_PAGE_UP,
    ZY_KEY_PAGE_DOWN,
    ZY_KEY_OTHER,
};

enum {
    ZY_FLAG_SHIFT = 1,
    ZY_FLAG_MODIFIER = 2,  // Control、Option、Command
    ZY_FLAG_CAPS_LOCK = 4,
    ZY_FLAG_KEYPAD = 8,
};

// 處理一次事件後外殼要做的事，依欄位順序套用。指標在下一次呼叫同一個 session 前有效。
typedef struct {
    bool handled;                    // 按鍵已處理，不要再交給 app
    const char *commit;              // 要送進文件的文字；空字串表示沒有
    bool has_marked;                 // 組字區要更新
    const char *marked;              // 組字區的新內容；空字串表示清掉
    uint32_t cursor;                 // 組字區游標（UTF-16 offset）
    const char *suggestion;          // 氣泡的文字（推薦的補完或打錯鍵的修正）；NULL 表示不顯示
    const char *badge;               // 剛切換模式要短暫顯示的字；NULL 表示沒有
    const char *const *candidates;   // 候選窗這一頁；candidate_count 為 0 表示關掉
    uint32_t candidate_count;
    uint32_t selected;
    uint32_t page;
    uint32_t pages;
} ZYUpdate;

// 開啟詞庫檔與學習記錄檔；失敗回傳 NULL。
ZYEngine *zy_engine_open(const char *data_path, const char *memory_path);
void zy_engine_clear_memory(ZYEngine *engine);
// 所有 app 都回到自動判斷中英。
void zy_engine_reset_english_only(ZYEngine *engine);
void zy_engine_cancel_shift(ZYEngine *engine);

ZYSession *zy_session_new(ZYEngine *engine);
void zy_session_free(ZYSession *session);
void zy_session_set_options(ZYSession *session, bool suggestions, bool shift_toggles_english);
// 輸入對象取得焦點。app 是它所屬的 app，英數模式每個 app 各自記住；模式跟上一個 app 一樣時回傳 NULL。
const ZYUpdate *zy_session_activate(ZYSession *session, const char *app);
const ZYUpdate *zy_session_key(ZYSession *session, uint32_t code, uint32_t ch, uint32_t flags);
void zy_session_shift_down(ZYSession *session, double time);
// 沒有切換模式時回傳 NULL。
const ZYUpdate *zy_session_shift_up(ZYSession *session, double time);
// 用滑鼠點候選窗這一頁的第幾個（從 0 開始）、翻頁；候選窗沒開時回傳 NULL。
const ZYUpdate *zy_session_pick(ZYSession *session, uint32_t index);
const ZYUpdate *zy_session_page(ZYSession *session, int32_t delta);
const ZYUpdate *zy_session_commit(ZYSession *session);

#endif
