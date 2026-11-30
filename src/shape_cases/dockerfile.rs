use super::*;

const IMAGE: &str = "# syntax=docker/dockerfile:1\nARG BASE=node:20\nFROM ${BASE} AS build\n# pin\nRUN npm ci && \\\n    npm run build\nENV A=1 B=\"x  y\"\n# pin\nCOPY --from=build /app /app\nCMD [\"node\", \"x.js\"]\n";

fn spanned(src: &str, line: usize) -> Option<&str> {
    let tree = parse(&DOCKERFILE, src).expect("parse");
    span_range(&DOCKERFILE, src, &tree, line).map(|(s, e)| &src[s..e])
}

#[test]
fn a_file_name_picks_the_dockerfile_grammar() {
    for name in [
        "Dockerfile",
        "svc/Dockerfile.dev",
        "Containerfile",
        "build/app.dockerfile",
    ] {
        assert_eq!(
            lang_for_path(Path::new(name)).map(|l| l.id),
            Some("dockerfile"),
            "{name}"
        );
    }
    assert!(lang_for_path(Path::new("Dockerfile.dockerignore")).is_none());
    assert!(!parse(&DOCKERFILE, IMAGE).unwrap().root_node().has_error());
}

#[test]
fn a_marker_spans_the_instruction_below_it() {
    assert_eq!(
        spanned(IMAGE, 4),
        Some("RUN npm ci && \\\n    npm run build")
    );
    assert_eq!(spanned(IMAGE, 8), Some("COPY --from=build /app /app"));
    assert_eq!(spanned("FROM a\n# pin\n", 2), None);
}

#[test]
fn an_instruction_change_moves_and_a_keyword_case_or_comment_stays() {
    for (from, to) in [("npm ci", "npm install"), ("npm ci &&", "npm ci  &&")] {
        moves(&DOCKERFILE, IMAGE, &IMAGE.replace(from, to), 4);
    }
    for (from, to) in [("/app /app", "/app /srv"), ("--from=build", "--from=base")] {
        moves(&DOCKERFILE, IMAGE, &IMAGE.replace(from, to), 8);
    }
    stays(&DOCKERFILE, IMAGE, &IMAGE.replace("RUN npm", "run npm"), 4);
    stays(&DOCKERFILE, IMAGE, &IMAGE.replace("COPY", "copy"), 8);
    stays(&DOCKERFILE, IMAGE, &IMAGE.replace("node:20", "node:22"), 4);
    stays(
        &DOCKERFILE,
        IMAGE,
        &IMAGE.replace("COPY --from", "COPY   --from"),
        8,
    );
    every_byte_reaches_the_walk(&DOCKERFILE, IMAGE, 4);
}
