//! The models the app offers. Files come from the official Hugging Face repository at a pinned
//! commit; size and SHA-256 are checked after download. Ids are a fixed list, so a command
//! argument never becomes a path of its own.

/// One file of a model.
pub struct ModelFile {
    pub name: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

/// A downloadable model.
pub struct ModelSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub languages: &'static str,
    pub hint: &'static str,
    pub repo: &'static str,
    pub revision: &'static str,
    pub license: &'static str,
    pub files: &'static [ModelFile],
}

impl ModelSpec {
    pub fn url(&self, file: &ModelFile) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo, self.revision, file.name
        )
    }

    pub fn page(&self) -> String {
        format!("https://huggingface.co/{}", self.repo)
    }

    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|f| f.bytes).sum()
    }
}

/// The model used when the UI names none.
pub const DEFAULT_MODEL: &str = "parakeet-v2";

/// The NeMo log-mel front end, the same file in both repositories.
const NEMO128: ModelFile = ModelFile {
    name: "nemo128.onnx",
    bytes: 139_764,
    sha256: "a9fde1486ebfcc08f328d75ad4610c67835fea58c73ba57e3209a6f6cf019e9f",
};
const CONFIG: ModelFile = ModelFile {
    name: "config.json",
    bytes: 97,
    sha256: "666903c76b9798caf2c210afd4f6cd60b08a8dbf9800ec8d7a3bc0d2148ac466",
};

pub const MODELS: &[ModelSpec] = &[
    ModelSpec {
        id: "parakeet-v2",
        name: "Parakeet TDT 0.6B v2",
        languages: "English",
        hint: "Best English accuracy. Punctuation and capitals.",
        repo: "istupakov/parakeet-tdt-0.6b-v2-onnx",
        revision: "0bbb45a3365852604aef28b538a8f066f4ccaa85",
        license: "CC-BY-4.0 (NVIDIA)",
        files: &[
            CONFIG,
            ModelFile {
                name: "vocab.txt",
                bytes: 9_384,
                sha256: "ec182b70dd42113aff6c5372c75cac58c952443eb22322f57bbd7f53977d497d",
            },
            NEMO128,
            ModelFile {
                name: "decoder_joint-model.int8.onnx",
                bytes: 8_998_286,
                sha256: "a449f49acd68979d418651dd2dcb737cc0f1bf0225e009e29ee326354edbf7d3",
            },
            ModelFile {
                name: "encoder-model.int8.onnx",
                bytes: 652_184_014,
                sha256: "3e0581fda6ab843888b51e56d7ee78b6d5bc3237ec113af1f732d1d5286aa155",
            },
        ],
    },
    ModelSpec {
        id: "parakeet-v3",
        name: "Parakeet TDT 0.6B v3",
        languages: "25 European languages, detected automatically",
        hint: "Multilingual. Slightly less accurate on English than v2.",
        repo: "istupakov/parakeet-tdt-0.6b-v3-onnx",
        revision: "8f23f0c03c8761650bdb5b40aaf3e40d2c15f1ce",
        license: "CC-BY-4.0 (NVIDIA)",
        files: &[
            CONFIG,
            ModelFile {
                name: "vocab.txt",
                bytes: 93_939,
                sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
            },
            NEMO128,
            ModelFile {
                name: "decoder_joint-model.int8.onnx",
                bytes: 18_202_004,
                sha256: "eea7483ee3d1a30375daedc8ed83e3960c91b098812127a0d99d1c8977667a70",
            },
            ModelFile {
                name: "encoder-model.int8.onnx",
                bytes: 652_183_999,
                sha256: "6139d2fa7e1b086097b277c7149725edbab89cc7c7ae64b23c741be4055aff09",
            },
        ],
    },
];

pub fn find(id: &str) -> Result<&'static ModelSpec, String> {
    MODELS
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| format!("unknown speech model `{id}`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_well_formed() {
        assert!(find(DEFAULT_MODEL).is_ok());
        assert!(find("../etc").is_err());
        for m in MODELS {
            assert!(
                m.revision.len() == 40,
                "{} revision must be a pinned commit",
                m.id
            );
            for f in m.files {
                assert_eq!(f.sha256.len(), 64);
                assert!(m.url(f).starts_with("https://huggingface.co/istupakov/"));
                assert!(!f.name.contains(['/', '\\']));
            }
            assert!(m.bytes() > 600_000_000);
        }
    }
}
