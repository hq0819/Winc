use super::*;

impl App {
    pub(in crate::app) fn scroll_agent(&mut self, x: f32, y: f32, pixels: f32) -> bool {
        if !self.agent_rects().body.contains(x, y) {
            return false;
        }
        let animations_on = self.animations_on();
        if let Some(panel) = &mut self.agent {
            if panel.workspace_prompt_open() {
                panel.scroll_workspace_prompt(pixels);
                self.request_redraw();
                return true;
            }
            if panel.queue_viewport.contains(x, y) {
                panel.queue_scroll = (panel.queue_scroll + pixels).max(0.0);
            } else if panel.field.view.area.contains(x, y) {
                panel.field.wheel_scroll(pixels);
            } else if panel.viewport.contains(x, y) {
                panel.scroll_viewport(pixels);
                if pixels != 0.0 {
                    panel.reveal_scrollbar(Instant::now(), animations_on);
                }
            }
            self.request_redraw();
        }
        true
    }
}
