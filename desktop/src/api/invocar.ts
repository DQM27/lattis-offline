/** Todos los módulos de `api/` llaman a los comandos con este `invoke`: un
 * solo punto por donde pasan, por si alguna vez hace falta envolverlos. */
export { invoke } from "@tauri-apps/api/core";
