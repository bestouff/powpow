use maud::{Markup, html};

/// A progressively enhanced textarea, shared by CMS and future draft forms.
pub(super) fn editor(id: &str, name: &str, body: &str) -> Markup {
    html! {
        div .markdown-editor data-image-prompt-bytes=(crate::markdown::IMAGE_PROMPT_BYTES)
            data-image-max-bytes=(crate::markdown::MAX_IMAGE_BYTES) {
            div .md-controls hidden {
                div .md-modes role="group" aria-label="Mode d’édition" {
                    button .button.is-small.is-link type="button" data-md-mode="write" aria-pressed="true"
                        title="Écrire" aria-label="Écrire" {
                        span .icon { i .fa-solid.fa-pen aria-hidden="true" {} }
                    }
                    button .button.is-small type="button" data-md-mode="preview" aria-pressed="false"
                        title="Aperçu" aria-label="Aperçu" {
                        span .icon { i .fa-solid.fa-eye aria-hidden="true" {} }
                    }
                }
                div .md-toolbar role="group" aria-label="Mise en forme et images" tabindex="0" {
                    @for (action, icon, title) in [
                        ("bold", "fa-bold", "Gras (Ctrl+B)"),
                        ("italic", "fa-italic", "Italique (Ctrl+I)"),
                        ("heading", "fa-heading", "Titre de section"),
                        ("list", "fa-list-ul", "Liste à puces"),
                        ("quote", "fa-quote-left", "Citation"),
                        ("link", "fa-link", "Insérer un lien"),
                    ] {
                        button .button.is-small type="button" data-md-action=(action) title=(title) aria-label=(title) {
                            span .icon { i class={"fa-solid " (icon)} aria-hidden="true" {} }
                        }
                    }
                    button .button.is-small type="button" data-md-upload title="Ajouter des images" aria-label="Ajouter des images" {
                        span .icon { i .fa-solid.fa-image aria-hidden="true" {} }
                    }
                    button .button.is-small type="button" data-md-gallery title="Choisir dans la galerie" aria-label="Choisir dans la galerie" {
                        span .icon { i .fa-solid.fa-images aria-hidden="true" {} }
                    }
                    input type="file" data-md-files multiple hidden accept="image/jpeg,image/png,image/gif,image/webp,image/avif";
                }
            }
            textarea .textarea.md-source id=(id) name=(name) rows="16"
                aria-describedby={(id) "-help"} placeholder="Écrivez votre contenu en Markdown…" { (body) }
            div .content.md-preview hidden tabindex="0" aria-label="Aperçu du contenu" {}
            details .md-help {
                summary { "Aide Markdown et images" }
                div .content.is-small id={(id) "-help"} {
                    p {
                        "Glissez-déposez ou collez des images dans l’éditeur, ou choisissez-les dans la galerie. "
                        "JPEG, PNG, GIF, WebP, AVIF — visez environ 512 Ko par image, toujours moins de 1 Mo. "
                        "Dès 512 Ko, un aperçu permet de choisir les dimensions et la qualité avant l’envoi. "
                        "Le texte entre crochets décrit l’image et peut être modifié."
                    }
                    p {
                        code { "**gras**" } " · " code { "*italique*" } " · "
                        code { "[texte](url)" } " pour un lien · " code { "## Titre" } " pour un titre · "
                        code { "- élément" } " pour une liste. Séparez les paragraphes par une ligne vide."
                    }
                }
            }
            p .help.md-status role="status" aria-live="polite" {}
            dialog .md-resize aria-labelledby={(id) "-resize-title"} {
                div .md-gallery-header {
                    h2 .title.is-5.mb-0 id={(id) "-resize-title"} { "Alléger l’image" }
                    button .delete type="button" data-md-resize-cancel title="Ignorer cette image" aria-label="Ignorer cette image" {}
                }
                p .help.md-resize-original {}
                p .help { "Visez environ 512 Ko par image, toujours moins de 1 Mo, pour un chargement rapide." }
                p .help { "Version JPEG sur fond blanc ; les images animées deviennent fixes." }
                div .md-resize-settings {
                    div {
                        label for={(id) "-image-dimension"} { "Dimensions : " output .md-resize-dimensions {} }
                        input type="range" id={(id) "-image-dimension"} data-md-dimension min="128" max="1600" step="1" value="1600";
                    }
                    div {
                        label for={(id) "-image-quality"} { "Qualité JPEG : " output .md-resize-quality {} }
                        input type="range" id={(id) "-image-quality"} data-md-quality min="30" max="95" step="1" value="82";
                    }
                }
                div .md-resize-preview {
                    img alt="Aperçu de l’image après compression";
                }
                div .md-resize-result {
                    output .md-resize-size aria-live="polite" {}
                    button .button.is-small type="button" data-md-resize-zoom
                        title="Afficher à 100 % pour vérifier la qualité" aria-label="Afficher à 100 % pour vérifier la qualité" aria-pressed="false" {
                        span .icon { i .fa-solid.fa-magnifying-glass-plus aria-hidden="true" {} }
                    }
                }
                p .help.md-resize-status role="status" aria-live="polite" {}
                div .md-resize-actions {
                    button .button.is-small type="button" data-md-keep-original title="Conserver l’original (moins de 1 Mo)" aria-label="Conserver l’original (moins de 1 Mo)" {
                        span .icon { i .fa-solid.fa-file-image aria-hidden="true" {} }
                    }
                    button .button.is-small.is-primary type="button" data-md-use-resized title="Utiliser l’image réduite" aria-label="Utiliser l’image réduite" {
                        span .icon { i .fa-solid.fa-check aria-hidden="true" {} }
                    }
                }
            }
            dialog .md-gallery aria-labelledby={(id) "-gallery-title"} {
                div .md-gallery-header {
                    h2 .title.is-5.mb-0 id={(id) "-gallery-title"} { "Choisir une photo de la galerie" }
                    button .delete type="button" data-md-close title="Fermer la galerie" aria-label="Fermer la galerie" {}
                }
                p .help.mb-3 { "Cliquez sur une photo pour l’insérer dans le texte. Une copie est conservée avec les images du contenu." }
                p .md-gallery-status role="status" aria-live="polite" {}
                div .md-gallery-grid {}
                button .button.is-small.mt-3 type="button" data-md-more hidden
                    title="Afficher plus de photos" aria-label="Afficher plus de photos" {
                    span .icon { i .fa-solid.fa-angles-down aria-hidden="true" {} }
                }
            }
        }
    }
}
