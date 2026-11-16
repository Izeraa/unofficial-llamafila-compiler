#!/usr/bin/env bash

# 🦀 Rust Compiler
# Lists .rs files in the current directory and lets the user choose
# a library format, a standalone executable, or a Cargo build.

if ! command -v rustc >/dev/null 2>&1; then
    echo "Erro: rustc não foi encontrado. Instale o compilador Rust primeiro."
    exit 1
fi

# 📂 List Rust source files
mapfile -t arquivos < <(find . -maxdepth 1 -type f -name '*.rs' -printf '%f\n' | sort)

if [ "${#arquivos[@]}" -eq 0 ]; then
    echo "Nenhum arquivo .rs encontrado no diretório atual."
    exit 1
fi

echo "Arquivos Rust encontrados:"
for i in "${!arquivos[@]}"; do
    printf "[%d] %s\n" "$((i + 1))" "${arquivos[$i]}"
done

# 🎯 Select source file
read -r -p "Selecione o arquivo: " escolha

if ! [[ "$escolha" =~ ^[0-9]+$ ]] || [ "$escolha" -lt 1 ] || [ "$escolha" -gt "${#arquivos[@]}" ]; then
    echo "Seleção inválida."
    exit 1
fi

# 💾 Store selected filename
arquivo="${arquivos[$((escolha - 1))]}"
nome="${arquivo%.rs}"

echo
echo "Compilar em:"
echo "[1] rustc direto (executar rustc arquivo.rs)"
echo "[2] rlib       (.rlib)"
echo "[3] dinâmica   (.so)"
echo "[4] estática   (.a)"
echo "[5] executável (rustc)"
echo "[6] Cargo      (cargo build)"
echo "[7] Biblioteca Panda (Rust 2021: PandaVulkan.rs ou engine Wayland)"

read -r -p "Escolha o tipo de compilação: " formato

# ⚙️ Select compiler type and output extension
case "$formato" in
    1)
        # 🦀 Execute the rustc command directly on the selected .rs file.
        # rustc creates the executable with the source filename as its output name.
        saida="$nome"
        comando=(rustc "$arquivo")
        ;;
    2)
        tipo="lib"
        extensao="rlib"
        saida="lib${nome}.${extensao}"
        comando=(rustc --edition 2021 --crate-type="$tipo" "$arquivo" -o "$saida")
        ;;
    3)
        tipo="cdylib"
        extensao="so"
        saida="lib${nome}.${extensao}"
        comando=(rustc --edition 2021 --crate-type="$tipo" "$arquivo" -o "$saida")
        ;;
    4)
        tipo="staticlib"
        extensao="a"
        saida="lib${nome}.${extensao}"
        comando=(rustc --edition 2021 --crate-type="$tipo" "$arquivo" -o "$saida")
        ;;
    5)
        # 🔨 Compile a standalone executable
        saida="$nome"
        comando=(rustc --edition 2021 "$arquivo" -o "$saida")
        ;;
    6)
        # 📦 Build the Cargo project in the current directory
        if ! command -v cargo >/dev/null 2>&1; then
            echo "Erro: cargo não foi encontrado. Instale o Rust completo."
            exit 1
        fi

        if [ ! -f "Cargo.toml" ]; then
            echo "Erro: Cargo.toml não encontrado no diretório atual."
            echo "Entre na pasta raiz do projeto Cargo e execute o script novamente."
            exit 1
        fi

        echo
        echo "Executando: cargo build"
        if cargo build; then
            echo "Compilação Cargo concluída com sucesso!"
            echo "Saída padrão: target/debug/"
            exit 0
        else
            echo "Erro durante a compilação Cargo."
            exit 1
        fi
        ;;
    7)
        # 🦀 Compile a Panda library using Rust 2021.
        # PandaVulkan.rs -> crate "panda_vulkan"; any other file (Violin/Guitar...)
        # -> crate named after the file, linked against libpanda_vulkan.rlib.
        tipo="lib"
        if [ "$arquivo" = "PandaVulkan.rs" ]; then
            nome_crate="panda_vulkan"
            comando=(rustc --edition 2021 --crate-type lib --crate-name "$nome_crate" -O "$arquivo" -o "lib${nome_crate}.rlib")
        else
            nome_crate="$(printf '%s' "$nome" | tr '[:upper:]' '[:lower:]' | tr -c 'a-z0-9_\n' '_')"
            if [ ! -f "libpanda_vulkan.rlib" ]; then
                echo "Erro: libpanda_vulkan.rlib não encontrada."
                echo "Compile primeiro o PandaVulkan.rs com esta mesma opção [7]."
                exit 1
            fi
            comando=(rustc --edition 2021 --crate-type lib --crate-name "$nome_crate" -O "$arquivo"
                     --extern "panda_vulkan=libpanda_vulkan.rlib" -o "lib${nome_crate}.rlib")
            if [ -d "deps" ]; then
                comando+=(-L "dependency=./deps")
            fi
            if [ "$arquivo" != "Wayland_Simulador_Engine_Guitar.rs" ]; then
                echo "Aviso: engines reais precisam de ash, wayland-client e wayland-protocols"
                echo "       (rlibs em ./deps via --extern ou use a opção [6] Cargo para Trumpet)."
            fi
        fi
        saida="lib${nome_crate}.rlib"
        ;;
    *)
        echo "Formato inválido."
        exit 1
        ;;
esac

# 🚀 Compile selected Rust file
echo
echo "Compilando: $arquivo"
echo "Saída: $saida"

if "${comando[@]}"; then
    echo "Compilação concluída com sucesso!"
else
    echo "Erro durante a compilação."
    exit 1
fi