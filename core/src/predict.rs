/// 續寫預測的外掛介面。
///
/// 內建的推薦只有詞庫補完（打到一半的英文字、中文詞）。語言模型這類體積大的預測器不隨輸入法安裝，
/// 由使用者另外下載，載入後用 [`crate::Engine::set_predictor`] 掛上來；沒掛就完全不影響打字。
pub trait Predictor: Send + Sync {
    /// `before`：游標前最近的文字（已送出的加上組字區）。回傳建議接在後面的文字。
    ///
    /// 每次按鍵都會呼叫，必須立刻回傳：算得慢的實作要自己在背景算，還沒算好就先回 None。
    fn predict(&self, before: &str) -> Option<String>;
}
