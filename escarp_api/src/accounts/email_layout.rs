// SPDX-License-Identifier: AGPL-3.0-only

pub(super) struct ActionEmail<'a> {
    pub(super) username: &'a str,
    pub(super) introduction: &'a str,
    pub(super) link: &'a str,
    pub(super) action: &'a str,
    pub(super) note: &'a str,
}

pub(super) fn render_action_email(email: &ActionEmail<'_>) -> String {
    let username = escape_html(email.username);
    let introduction = escape_html(email.introduction);
    let link = escape_html(email.link);
    let action = escape_html(email.action);
    let note = escape_html(email.note);
    format!(
        "<!DOCTYPE html>\n\
         <html lang=\"en\">\n\
         <body style=\"margin:0;padding:24px;background:#f0f4f8;color:#161b22;\
         font-family:system-ui,-apple-system,'Segoe UI',sans-serif;line-height:1.5\">\n\
         <div style=\"max-width:520px;margin:0 auto;padding:32px;background:#ffffff;\
         border-radius:12px\">\n\
         <p style=\"margin:0 0 24px;font-size:20px;font-weight:700;color:#c2410c\">Escarp</p>\n\
         <p>Hello {username},</p>\n\
         <p>{introduction}</p>\n\
         <p style=\"margin:24px 0\"><a href=\"{link}\" style=\"display:inline-block;\
         padding:12px 20px;border-radius:8px;background:#006697;color:#ffffff;\
         font-weight:600;text-decoration:none\">{action}</a></p>\n\
         <p style=\"color:#4f565f;font-size:14px\">{note}</p>\n\
         </div>\n\
         </body>\n\
         </html>\n"
    )
}

fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_html_special_characters() {
        assert_eq!(
            escape_html(r#"<a href="x">&'</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;&lt;/a&gt;"
        );
    }
}
