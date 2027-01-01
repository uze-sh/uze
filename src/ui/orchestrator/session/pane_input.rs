//! What reaches a pane: its keys, encoded for the program in it, and pastes.

use super::*;

impl Attach<'_> {
    /// Nothing of uze's is open, so the key belongs to the pane: encode
    /// it for the PTY and record what it does to the prompt buffer.
    pub(super) fn pane_key(&mut self, key: KeyEvent, chord: Chord) {
        if let Some(bytes) = encode_key(key) {
            let pane = self.model.focused_pane();
            // `encode_key` emits a bare CR for Enter and 0x03
            // for Ctrl+C, so these are exact byte comparisons
            // rather than a substring scan that a pasted or
            // multi-byte sequence could trip.
            let submitted = bytes.as_slice() == *b"\r";
            let cancelled = bytes.as_slice() == [3u8];
            let prompt = if submitted {
                self.model
                    .remembered
                    .prompt_buffers
                    .entry(pane)
                    .or_default()
                    .submit()
            } else {
                if cancelled {
                    self.model.remembered.prompt_buffers.remove(&pane);
                } else {
                    self.model
                        .remembered
                        .prompt_buffers
                        .entry(pane)
                        .or_default()
                        .apply(chord);
                }
                None
            };
            // Forwarded before anything is recorded: the pane's
            // own responsiveness must never wait on history.
            let _ = send_request(&mut self.stream, &ClientRequest::Input { pane, bytes });
            self.model.note_pane_input(pane);
            if submitted {
                self.model
                    .note_agent_prompt_submission(pane, &self.identities, prompt.as_deref());
            }
        }
    }

    /// Bracketed paste. Only three surfaces take one: the new agent's directory step, a
    /// rename buffer, and — with nothing open — the focused pane.
    pub(super) fn paste(&mut self, text: String) -> Flow {
        match text {
            _ if self.model.overlay_typing() => self.model.paste_into_overlay(&text),
            _ if self.model.drawer_typing() => self.model.paste_into_drawer(&text),
            _ if self.model.directory_step.is_some() => {
                if let Some(step) = self.model.directory_step.as_mut() {
                    let text = text.trim_end_matches(['\r', '\n']);
                    if step.overrides.is_some() {
                        text.chars()
                            .for_each(|character| step.type_override(character));
                    } else {
                        step.picker.pasted(text);
                    }
                }
                self.model.dirty = true;
            }
            _ if self.model.renaming.is_some() => {
                if let Some((_, buffer)) = self.model.renaming.as_mut() {
                    buffer.insert_str(text.trim_end_matches(['\r', '\n']));
                }
                self.model.dirty = true;
            }
            _ if self.model.inspector.edit.is_some() => {
                if let Some((_, buffer)) = self.model.inspector.edit.as_mut() {
                    buffer.insert_str(text.trim_end_matches(['\r', '\n']));
                }
                self.model.dirty = true;
            }
            _ if self.model.open_typing() => {
                let space = self.surface_space();
                self.model.paste_into_open(&text, space);
            }
            _ if self.model.no_modal_open() => {
                let pane = self.model.focused_pane();
                self.model
                    .remembered
                    .prompt_buffers
                    .entry(pane)
                    .or_default()
                    .paste(&text);
                forward_paste(&mut self.stream, &self.model, &text);
                self.model.note_pane_paste(pane);
            }
            _ => {}
        }
        Flow::Continue
    }
}
