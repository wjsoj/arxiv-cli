use crate::models::Paper;
use scraper::{Html, Selector};

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("valid selector")
}

fn text(el: scraper::ElementRef) -> String {
    el.text().collect::<String>().trim().to_string()
}

/// Parse an arxiv /abs/<id> page.
pub fn parse_abs(html: &str, id: &str) -> Paper {
    let doc = Html::parse_document(html);

    let title = doc
        .select(&sel("h1.title"))
        .next()
        .map(|e| {
            let mut t = text(e);
            if let Some(stripped) = t.strip_prefix("Title:") {
                t = stripped.trim().to_string();
            }
            t
        })
        .unwrap_or_default();

    let authors: Vec<String> = doc
        .select(&sel("div.authors a"))
        .map(text)
        .collect();

    let abstract_text = doc
        .select(&sel("blockquote.abstract"))
        .next()
        .map(|e| {
            let mut t = text(e);
            if let Some(stripped) = t.strip_prefix("Abstract:") {
                t = stripped.trim().to_string();
            }
            t
        });

    let categories: Vec<String> = doc
        .select(&sel("td.tablecell.subjects"))
        .next()
        .map(|e| {
            text(e)
                .split(';')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let submitted = doc
        .select(&sel("div.dateline"))
        .next()
        .map(text);

    Paper {
        id: id.to_string(),
        title,
        authors,
        abstract_text,
        categories,
        submitted,
        abs_url: Paper::abs_url(id),
        pdf_url: Paper::pdf_url(id),
    }
}

/// Parse the HTML search results page at arxiv.org/search/?query=...
pub fn parse_search(html: &str) -> Vec<Paper> {
    let doc = Html::parse_document(html);
    let item_sel = sel("li.arxiv-result");
    let title_sel = sel("p.title");
    let authors_sel = sel("p.authors a");
    let abstract_sel = sel("span.abstract-full");
    let id_link_sel = sel("p.list-title a");
    let tag_sel = sel("div.tags span.tag");

    let mut out = Vec::new();
    for item in doc.select(&item_sel) {
        let title = item.select(&title_sel).next().map(text).unwrap_or_default();
        let authors: Vec<String> = item.select(&authors_sel).map(text).collect();
        let abstract_text = item.select(&abstract_sel).next().map(|e| {
            let t = text(e);
            t.trim_end_matches("△ Less").trim().to_string()
        });

        let id = item
            .select(&id_link_sel)
            .next()
            .and_then(|a| a.value().attr("href"))
            .and_then(|href| href.rsplit('/').next())
            .unwrap_or("")
            .to_string();

        let categories: Vec<String> = item.select(&tag_sel).map(text).collect();

        if id.is_empty() {
            continue;
        }

        out.push(Paper {
            id: id.clone(),
            title,
            authors,
            abstract_text,
            categories,
            submitted: None,
            abs_url: Paper::abs_url(&id),
            pdf_url: Paper::pdf_url(&id),
        });
    }
    out
}

/// Parse an arxiv /list/<cat>/<yymm> listing page.
pub fn parse_listing(html: &str) -> Vec<Paper> {
    let doc = Html::parse_document(html);
    let dt_sel = sel("dl#articles dt, dl dt");
    let dd_sel_title = sel("div.list-title");
    let dd_sel_authors = sel("div.list-authors a");
    let dd_sel_subjects = sel("div.list-subjects");

    let mut out = Vec::new();
    for dt in doc.select(&dt_sel) {
        let id = dt
            .select(&sel("a[title='Abstract']"))
            .next()
            .and_then(|a| a.value().attr("href"))
            .and_then(|href| href.rsplit('/').next())
            .unwrap_or("")
            .to_string();

        if id.is_empty() {
            continue;
        }

        // Sibling dd
        let dd = dt
            .next_sibling()
            .and_then(|n| n.next_sibling())
            .and_then(scraper::ElementRef::wrap);

        let (title, authors, categories) = if let Some(dd) = dd {
            let title = dd.select(&dd_sel_title).next().map(|e| {
                let mut t = text(e);
                if let Some(s) = t.strip_prefix("Title:") {
                    t = s.trim().to_string();
                }
                t
            }).unwrap_or_default();
            let authors: Vec<String> = dd.select(&dd_sel_authors).map(text).collect();
            let categories: Vec<String> = dd
                .select(&dd_sel_subjects)
                .next()
                .map(|e| {
                    text(e)
                        .trim_start_matches("Subjects:")
                        .split(';')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            (title, authors, categories)
        } else {
            (String::new(), vec![], vec![])
        };

        out.push(Paper {
            id: id.clone(),
            title,
            authors,
            abstract_text: None,
            categories,
            submitted: None,
            abs_url: Paper::abs_url(&id),
            pdf_url: Paper::pdf_url(&id),
        });
    }
    out
}
