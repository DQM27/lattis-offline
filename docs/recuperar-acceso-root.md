# Recuperar el acceso de Root

Para cuando el único Root (o todos) olvidó su contraseña. Si hay otro Root
que sí puede entrar, es más simple que le dé una clave temporal desde
**Usuarios**.

## Qué hace falta

- La **clave de recuperación** de los respaldos (la que se anotó en papel al
  crear el superusuario o al generar una clave nueva en Sistema → Respaldos).
  Sin ella no hay recuperación: es lo que protege esta herramienta.
- La sesión de Windows del equipo donde está instalada la app.
- La app **cerrada**.

## Cómo

En una terminal (PowerShell o `cmd`):

```
& "C:\Program Files\Lattis Offline\Lattis Offline.exe" --recuperar-root
```

(La ruta puede cambiar según dónde se instaló.) Se abre una ventana de
consola que:

1. lista los usuarios Root y pide elegir uno;
2. pide la clave de recuperación sin mostrarla (tres intentos);
3. hace un respaldo antes de tocar nada (`antes-de-recuperar-root`);
4. da una **clave temporal**, que hay que cambiar al entrar, y reactiva al
   usuario si estaba inactivo;
5. deja constancia en **Auditoría** ("Acceso de Root recuperado"), con el
   usuario de Windows y el nombre del equipo.

Si el equipo nunca tuvo clave de recuperación, o la app está abierta, se
niega sin cambiar nada.
