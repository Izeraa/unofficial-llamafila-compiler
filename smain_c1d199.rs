use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

// Lê os valores de RAM do Linux (/proc/meminfo).
// Retorna (RAM total em kB, RAM disponível em kB).
fn read_ram_info() -> Option<(u64, u64)> {
    let contents = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total = None;
    let mut available = None;

    for line in contents.lines() {
        if let Some(value) = line.strip_prefix("MemTotal:") {
            total = value.split_whitespace().next()?.parse::<u64>().ok();
        } else if let Some(value) = line.strip_prefix("MemAvailable:") {
            available = value.split_whitespace().next()?.parse::<u64>().ok();
        }
    }

    Some((total?, available?))
}

fn gib_from_kb(kb: u64) -> f64 {
    kb as f64 / 1024.0 / 1024.0
}

fn ask(prompt: &str) -> Result<String, Box<dyn std::error::Error>> {
    print!("{}", prompt);
    io::stdout().flush()?;

    let mut value = String::new();
    io::stdin().read_line(&mut value)?;
    Ok(value.trim().to_string())
}

// Executa --list-devices e reúne stdout + stderr, pois o backend pode
// escrever a relação de dispositivos em qualquer um dos dois fluxos.
fn list_llamafile_devices(executable: &Path) -> String {
    // Binários APE precisam ser iniciados via `sh` (senão: Exec format error).
    match Command::new("sh").arg(executable).arg("--list-devices").output() {
        Ok(output) => {
            let mut text = String::from_utf8_lossy(&output.stdout).to_string();
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.trim().is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&stderr);
            }
            text
        }
        Err(error) => format!("Não foi possível consultar os dispositivos: {}", error),
    }
}


// Faz download para um arquivo temporário e só o renomeia quando termina.
// Isso evita deixar um modelo incompleto com o nome definitivo.
fn download_file(
    url: &str,
    dest: &Path,
    description: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("A URL precisa começar com http:// ou https://".into());
    }

    println!("\n🔍 Baixando {} de:\n{}", description, url);

    let response = match ureq::get(url).call() {
        Ok(response) => response,
        Err(ureq::Error::Status(code, _response)) => {
            return Err(format!(
                "Falha HTTP {} ao baixar {}",
                code, description
            ).into());
        }
        Err(ureq::Error::Transport(error)) => {
            return Err(format!(
                "Falha de conexão ao baixar {}: {}",
                description, error
            ).into());
        }
    };

    let temp_path = dest.with_extension("download-part");
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let mut reader = response.into_reader();
        let mut file = File::create(&temp_path)?;
        io::copy(&mut reader, &mut file)?;
        file.flush()?;
        fs::rename(&temp_path, dest)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    } else {
        println!("✅ {} baixado com sucesso.", description);
    }
    result
}

fn valid_model_filename(name: &str) -> bool {
    !name.is_empty()
        && name.ends_with(".gguf")
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

struct ModelOption {
    group: &'static str,
    label: &'static str,
    size: &'static str,
    url: &'static str,
    warn: &'static str,
}

const TXT: &str = "📝 Texto e Código (leves e médios)";
const IMG: &str = "🖼️  Imagem (SD-Turbo)";
const HEAVY: &str = "🏋️  Modelos pesados (código)";
const IMG_WARN: &str = "⚠️ Modelo de imagem (Stable Diffusion): não é um LLM. Os argumentos de texto (-c, -n, --threads) do .args não se aplicam e o llamafile pode não conseguir usá-lo com -m.";
const HEAVY_WARN: &str = "⚠️ Modelo grande: o empacotamento copia o modelo para dentro do llamafile, então precisa de espaço em disco para o arquivo duas vezes; e a RAM precisa comportar o modelo.";

const MODELS: &[ModelOption] = &[
    ModelOption { group: TXT, label: "Qwen 2.5 Coder 0.5B", size: "420 MB", url: "https://huggingface.co/Qwen/Qwen2.5-Coder-0.5B-Instruct-GGUF/resolve/main/qwen2.5-coder-0.5b-instruct-q5_k_m.gguf", warn: "" },
    ModelOption { group: TXT, label: "Qwen 3 0.6B", size: "640 MB", url: "https://huggingface.co/Qwen/Qwen3-0.6B-GGUF/resolve/main/Qwen3-0.6B-Q8_0.gguf", warn: "" },
    ModelOption { group: TXT, label: "Qwen 2.5 0.5B", size: "400 MB", url: "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf", warn: "" },
    ModelOption { group: TXT, label: "Llama 3.2 1B", size: "770 MB", url: "https://huggingface.co/bartowski/Llama-3.2-1B-Instruct-GGUF/resolve/main/Llama-3.2-1B-Instruct-Q4_K_M.gguf", warn: "" },
    ModelOption { group: TXT, label: "Gemma 3 1B", size: "806 MB", url: "https://huggingface.co/unsloth/gemma-3-1b-it-GGUF/resolve/main/gemma-3-1b-it-Q4_K_M.gguf", warn: "" },
    ModelOption { group: TXT, label: "Qwen 2.5 Coder 1.5B", size: "1.0 GB", url: "https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/resolve/main/qwen2.5-coder-1.5b-instruct-q4_k_m.gguf", warn: "" },
    ModelOption { group: TXT, label: "Qwen 2.5 1.5B", size: "1.0 GB", url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf", warn: "" },
    ModelOption { group: TXT, label: "SmolLM2 1.7B", size: "1.0 GB", url: "https://huggingface.co/HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF/resolve/main/smollm2-1.7b-instruct-q4_k_m.gguf", warn: "" },
    ModelOption { group: TXT, label: "Qwen 3 1.7B", size: "1.2 GB", url: "https://huggingface.co/bartowski/Qwen_Qwen3-1.7B-GGUF/resolve/main/Qwen_Qwen3-1.7B-Q4_K_M.gguf", warn: "" },
    ModelOption { group: TXT, label: "Qwen 2.5 3B", size: "1.9 GB", url: "https://huggingface.co/Qwen/Qwen2.5-3B-Instruct-GGUF/resolve/main/qwen2.5-3b-instruct-q4_k_m.gguf", warn: "" },
    ModelOption { group: TXT, label: "Llama 3.2 3B", size: "2.0 GB", url: "https://huggingface.co/bartowski/Llama-3.2-3B-Instruct-GGUF/resolve/main/Llama-3.2-3B-Instruct-Q4_K_M.gguf", warn: "" },
    ModelOption { group: IMG, label: "SD-Turbo q4_0", size: "1.8 GB", url: "https://huggingface.co/samoudi/sd-turbo-gguf/resolve/main/sd_turbo_q4_0.gguf", warn: IMG_WARN },
    ModelOption { group: IMG, label: "SD-Turbo q8_0", size: "2.1 GB", url: "https://huggingface.co/samoudi/sd-turbo-gguf/resolve/main/sd_turbo_q8_0.gguf", warn: IMG_WARN },
    ModelOption { group: HEAVY, label: "Qwen 2.5 Coder 3B f16", size: "6.2 GB", url: "https://huggingface.co/bartowski/Qwen2.5-Coder-3B-Instruct-GGUF/resolve/main/Qwen2.5-Coder-3B-Instruct-f16.gguf", warn: HEAVY_WARN },
    ModelOption { group: HEAVY, label: "DeepSeek Coder 6.7B Q3_K_L", size: "3.3 GB", url: "https://huggingface.co/second-state/Deepseek-Coder-6.7B-Instruct-GGUF/resolve/main/deepseek-coder-6.7b-instruct-Q3_K_L.gguf", warn: HEAVY_WARN },
    ModelOption { group: HEAVY, label: "Qwen 2.5 Coder 7B f16", size: "15.2 GB", url: "https://huggingface.co/bartowski/Qwen2.5-Coder-7B-Instruct-GGUF/resolve/main/Qwen2.5-Coder-7B-Instruct-f16.gguf", warn: HEAVY_WARN },
];

// Converte uma entrada da tabela em (nome do .gguf, URL, nome do .llamafile).
fn model_from_entry(m: &ModelOption) -> (String, String, String) {
    let name = m.url.rsplit('/').next().unwrap_or("modelo.gguf").to_string();
    let output = format!("{}.llamafile", name.trim_end_matches(".gguf"));
    if !m.warn.is_empty() {
        println!("\n{}", m.warn);
    }
    (name, m.url.to_string(), output)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let version = "0.10.6";
    let base_url = format!(
        "https://github.com/mozilla-ai/llamafile/releases/download/{}",
        version
    );
    let llamafile_url = format!("{}/llamafile-{}", base_url, version);
    let zipalign_url = format!("{}/zipalign-{}", base_url, version);

    // ==========================================
    // 1. SELEÇÃO DO MODELO
    // ==========================================

    println!("========================================");
    println!(" 🦊 SELECIONE O MODELO LLAMAFILE");
    println!("========================================");

    let mut last_group = "";
    for (i, m) in MODELS.iter().enumerate() {
        if m.group != last_group {
            println!("\n {}", m.group);
            last_group = m.group;
        }
        println!("  [{:>2}] {} (~{})", i + 1, m.label, m.size);
    }
    let custom_option = MODELS.len() + 1;
    println!("\n  [{:>2}] Mandar URL (usar link próprio de um modelo GGUF)", custom_option);

    let choice = ask(&format!("\nDigite a opção (1-{}): ", custom_option))?;
    let selected = choice
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=custom_option).contains(n));

    let (model_name, model_url, output_name) = match selected {
        Some(n) if n <= MODELS.len() => model_from_entry(&MODELS[n - 1]),
        Some(_) => {
            println!("\nCole o link direto para o arquivo do modelo GGUF.");
            println!("Exemplo: https://huggingface.co/usuario/modelo/resolve/main/modelo.gguf");
            let url = ask("\nURL do modelo: ")?;
            if !(url.starts_with("https://") || url.starts_with("http://")) {
                return Err("URL inválida: use um endereço HTTP ou HTTPS.".into());
            }

            let url_without_query = url.split('?').next().unwrap_or(&url);
            let inferred_name = url_without_query
                .rsplit('/')
                .next()
                .filter(|name| !name.is_empty())
                .unwrap_or("");

            let suggested_name = if inferred_name.ends_with(".gguf") {
                inferred_name.to_string()
            } else {
                String::new()
            };

            let typed_name = ask(&format!(
                "Nome do arquivo GGUF [{}]: ",
                if suggested_name.is_empty() { "modelo.gguf" } else { &suggested_name }
            ))?;

            let name = if typed_name.trim().is_empty() {
                if suggested_name.is_empty() {
                    "modelo.gguf".to_string()
                } else {
                    suggested_name
                }
            } else {
                typed_name.trim().to_string()
            };

            if !valid_model_filename(&name) {
                return Err(
                    "Nome inválido. Use somente letras, números, ponto, hífen e sublinhado; o arquivo deve terminar em .gguf.".into()
                );
            }

            let stem = name.trim_end_matches(".gguf");
            let output = format!("{}.llamafile", stem);
            (name, url, output)
        }
        None => {
            println!("⚠️ Opção inválida! Usando a opção padrão [1].\n");
            model_from_entry(&MODELS[0])
        }
    };

    println!("\n📦 Modelo selecionado: {}", model_name);
    println!("🌐 Origem: {}", model_url);

    // ==========================================
    // 2. DIRETÓRIOS
    // ==========================================

    let base_dir = dirs::home_dir()
        .ok_or("Não foi possível encontrar o diretório home")?
        .join("Aplicativos/llamafile");
    let models_dir = base_dir.join("models");
    fs::create_dir_all(&models_dir)?;

    // ==========================================
    // 4. MOTOR LLAMAFILE
    // ==========================================

    let llamafile_path = base_dir.join("llamafile");
    if !llamafile_path.exists() {
        download_file(&llamafile_url, &llamafile_path, "Motor Llamafile")?;
    } else {
        println!("📦 Executável llamafile já existe.");
    }

    // ==========================================
    // 5. ZIPALIGN
    // ==========================================

    let zipalign_path = base_dir.join("zipalign");
    if !zipalign_path.exists() {
        download_file(&zipalign_url, &zipalign_path, "Ferramenta zipalign")?;
    } else {
        println!("📦 Ferramenta zipalign já existe.");
    }

    // ==========================================
    // 6. PERMISSÕES
    // ==========================================

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&llamafile_path, fs::Permissions::from_mode(0o755))?;
        fs::set_permissions(&zipalign_path, fs::Permissions::from_mode(0o755))?;
    }

    // ==========================================
    // 7. DETECÇÃO DE RAM E DISPOSITIVOS GPU
    // ==========================================

    println!("\n========================================");
    println!("        🧠 MEMÓRIA DO COMPUTADOR          ");
    println!("==========================================");

    if let Some((ram_total, ram_available)) = read_ram_info() {
        println!("RAM total:       {:.2} GiB", gib_from_kb(ram_total));
        println!("RAM disponível:  {:.2} GiB", gib_from_kb(ram_available));
    } else {
        println!("Não foi possível ler /proc/meminfo.");
    }

    println!("\n========================================");
    println!(" 🎮 DISPOSITIVOS RECONHECIDOS PELO LLAMAFILE");
    println!("========================================");

    let device_report = list_llamafile_devices(&llamafile_path);
    if device_report.trim().is_empty() {
        println!("O Llamafile não retornou uma lista de dispositivos.");
    } else {
        println!("{}", device_report.trim());
    }
    println!("\nUse o identificador mostrado pelo Llamafile (por exemplo: CUDA0, Vulkan0 ou ROCm0).");
    println!("A memória exibida é a informação reportada pelo backend; pode não representar a VRAM livre neste instante.");

    // ==========================================
    // 8. SELEÇÃO DO BACKEND / HARDWARE
    // ==========================================

    println!("\n========================================");
    println!(" ⚙️ SELECIONE O HARDWARE");
    println!("========================================");
    println!(" [1] Somente CPU");
    println!("     Usa o processador; não solicita aceleração por GPU.");
    println!(" [2] Intel integrada + CPU (Vulkan)");
    println!("     Backend automático; informe o identificador Vulkan da Intel (ex.: Vulkan0).");
    println!(" [3] NVIDIA + CPU (CUDA)");
    println!("     Usa CUDA; precisa de driver NVIDIA compatível.");
    println!(" [4] AMD Radeon RX + CPU (ROCm/HIP)");
    println!("     Usa ROCm/HIP; requer biblioteca ggml-rocm compatível.");
    println!(" [5] GPU automática + CPU");
    println!("     Deixa o Llamafile escolher um backend disponível.");

    let hardware = ask("\nHardware (1-5): ")?;

    let (gpu_backend, usa_gpu) = match hardware.as_str() {
        "1" => ("disable", false),
        "2" => ("auto", true), // --gpu não tem "vulkan"; a Intel é escolhida via --device
        "3" => ("nvidia", true),
        "4" => ("amd", true),
        "5" => ("auto", true),
        _ => {
            println!("⚠️ Opção inválida. Usando somente CPU.");
            ("disable", false)
        }
    };

    // O nome do dispositivo deve ser exatamente o identificador mostrado
    // em --list-devices. Deixar vazio permite ao backend escolher.
    let selected_device = if usa_gpu {
        let typed_device = ask(
            "\nDigite o identificador exato da GPU (ex.: Vulkan0/CUDA0/ROCm0).\nPressione ENTER para seleção automática: ",
        )?;

        if typed_device.is_empty() {
            None
        } else if device_report.contains(&typed_device) {
            Some(typed_device)
        } else {
            println!("⚠️ Esse identificador não apareceu na lista. O dispositivo não será fixado; o backend escolherá automaticamente.");
            None
        }
    } else {
        None
    };

    // ==========================================
    // 9. PERFIL DE DESEMPENHO
    // ==========================================

    let total_threads = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(2);

    println!("\n========================================");
    println!(" ⚡ PERFIL DE DESEMPENHO");
    println!("========================================");
    println!(" [1] Econômico       | 1 thread  | contexto 1024");
    println!(" [2] Equilibrado     | metade das threads | contexto 2048");
    println!(" [3] Alto desempenho | todas as threads | contexto 4096");
    println!(" [4] Máximo          | todas as threads | contexto 8192");

    let performance = ask("\nDesempenho (1-4): ")?;

    let (threads, context) = match performance.as_str() {
        "1" => (1, 1024),
        "2" => (std::cmp::max(1, total_threads / 2), 2048),
        "3" => (total_threads, 4096),
        "4" => (total_threads, 8192),
        _ => {
            println!("⚠️ Perfil inválido. Usando equilibrado.");
            (std::cmp::max(1, total_threads / 2), 2048)
        }
    };

    // ==========================================
    // 10. CAMADAS A ENVIAR PARA A GPU
    // ==========================================

    let gpu_layers = if usa_gpu {
        println!("\n========================================");
        println!(" 🎮 QUANTIDADE DE CAMADAS NA GPU");
        println!("========================================");
        println!(" [1] Mínimo    | 1 camada");
        println!(" [2] Parcial   | 20 camadas");
        println!(" [3] Máximo    | 999 (todas as possíveis)");
        println!(" [4] Personalizado");

        let layers = ask("\nCamadas GPU (1-4): ")?;
        let value = match layers.as_str() {
            "1" => 1,
            "2" => 20,
            "3" => 999,
            "4" => {
                let custom = ask("Digite a quantidade de camadas: ")?;
                custom.parse::<i32>()?
            }
            _ => {
                println!("⚠️ Opção inválida. Usando máximo.");
                999
            }
        };

        if value < 0 {
            return Err("A quantidade de camadas não pode ser negativa.".into());
        }
        value
    } else {
        0
    };

    // ==========================================
    // 11. RESUMO DA CONFIGURAÇÃO
    // ==========================================

    println!("\n========================================");
    println!(" CONFIGURAÇÃO ESCOLHIDA");
    println!("========================================");
    println!("Backend:          {}", gpu_backend);
    println!("Dispositivo:     {}", selected_device.as_deref().unwrap_or("automático / não fixado"));
    println!("Threads CPU:     {}", threads);
    println!("Contexto:        {}", context);
    println!("Camadas GPU:     {}", gpu_layers);
    println!("RAM total/disponível: consultar os valores detectados acima");

    if usa_gpu && gpu_layers > 0 {
        println!("Modo: CPU + GPU (as camadas não transferidas ficam na CPU)");
    } else {
        println!("Modo: somente CPU");
    }

    // ==========================================
    // 12. MODELO GGUF
    // ==========================================

    let model_path = models_dir.join(&model_name);
    if !model_path.exists() {
        download_file(&model_url, &model_path, "Modelo GGUF")?;
    } else {
        println!("\n📦 Modelo já existe localmente.");
    }

    // ==========================================
    // 13. CRIAR ARQUIVO .ARGS
    // ==========================================

    println!("\n📝 Criando arquivo de argumentos (.args)...");
    let args_path = models_dir.join(".args");

    let mut args = vec![
        "-m".to_string(),
        format!("/zip/{}", model_name),
        "-c".to_string(),
        context.to_string(),
        "-n".to_string(),
        "512".to_string(),
        "--threads".to_string(),
        threads.to_string(),
        "--gpu".to_string(),
        gpu_backend.to_string(),
        "-ngl".to_string(),
        gpu_layers.to_string(),
        "--load-mode".to_string(),
        "mmap".to_string(),
    ];

    // Mantém a seleção pelo identificador exato exibido em --list-devices.
    if let Some(device) = selected_device {
        args.push("--device".to_string());
        args.push(device);
    }

    // "..." precisa ser a última linha: repassa --server, --port etc. ao llamafile.
    args.push("...".to_string());

    fs::write(&args_path, format!("{}\n", args.join("\n")))?;

    // ==========================================
    // 14. EMPACOTAR EXECUTÁVEL + MODELO
    // ==========================================

    println!("\n📦 Empacotando executável final ({})...", output_name);
    let output_path = base_dir.join(output_name);
    let _ = fs::remove_file(&output_path);
    fs::copy(&llamafile_path, &output_path)?;

    let status = Command::new("sh")
        .arg(&zipalign_path)
        .current_dir(&models_dir)
        .arg("-j0")
        .arg(&output_path)
        .arg(&model_name)
        .arg(".args")
        .status()?;

    let _ = fs::remove_file(&args_path);

    if !status.success() {
        return Err(format!(
            "zipalign falhou com código de saída: {:?}",
            status.code()
        )
        .into());
    }

    // ==========================================
    // 15. CONCLUÍDO
    // ==========================================

    println!("\n========================================");
    println!(" ✅ LLAMAFILE CRIADO COM SUCESSO!");
    println!("========================================");
    println!("📁 Arquivo: {}", output_path.display());
    println!("▶️ Executar: sh {}", output_path.display());
    println!("🌐 Servidor Web: sh {} --server", output_path.display());

    Ok(())
}
