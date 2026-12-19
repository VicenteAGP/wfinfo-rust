use strsim::levenshtein;

/// Devuelve el nombre de item más parecido al texto leído por OCR.
/// `max_dist` limita cuántos caracteres de diferencia se toleran.
pub fn best_match<'a>(ocr: &str, names: impl Iterator<Item = &'a String>, max_dist: usize) -> Option<&'a String> {
    let q = ocr.trim().to_lowercase();
    names
        .map(|n| (levenshtein(&q, &n.to_lowercase()), n))
        .filter(|(d, _)| *d <= max_dist)
        .min_by_key(|(d, _)| *d)
        .map(|(_, n)| n)
}

/// Como `best_match`, pero devuelve también la distancia y el segundo mejor
/// candidato (útil para depurar confusiones).
pub fn best_two<'a>(ocr: &str, names: impl Iterator<Item = &'a String>) -> Vec<(usize, &'a String)> {
    let q = ocr.trim().to_lowercase();
    let mut v: Vec<_> = names.map(|n| (levenshtein(&q, &n.to_lowercase()), n)).collect();
    v.sort_by_key(|(d, _)| *d);
    v.truncate(2);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrige_errores_de_ocr() {
        let names = vec!["Frost Prime Set".to_string(), "Wyrm Prime Blueprint".to_string()];
        assert_eq!(
            best_match("Wyrm Prirne Blueprlnt", names.iter(), 4),
            Some(&names[1])
        );
        assert_eq!(best_match("xxxxxxxx", names.iter(), 4), None);
    }
}
