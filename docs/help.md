# Help Documentation

RPGMDec is easy to use: pick **Decrypt** or **Encrypt** in the mode selector above the file list, then drop the files, or a folder containing them, into the window. Archive file names use the encoding chosen in the encoding selector beside it.

Only files for the selected mode are imported. Decrypt mode takes encrypted archives and assets; Encrypt mode takes decrypted assets and folders for packing archives. Switching modes clears the list.

Imported entries appear in a list on the left.

Open or drop the game directory to preserve nested asset paths. If the input contains several archives or supports several operations, enter the number of the one you want. An unreadable source folder stops the import and leaves the current list in place.

Each successful operation creates its own timestamped output folder in local time. The app adds a numeric suffix when the name is already in use. A failed operation discards its temporary output. Previews are limited to 256 MiB per file. PNG previews also cap the decoded image size. You can still extract larger entries and open them separately.

## Decryption

After importing encrypted archives or assets, the program enters decryption state and shows a `Decrypt` button in the bottom-left corner.

Decryption requires an output directory: type it in or pick it with the `Select Output Directory` button.

To decrypt only some assets, select them. To check a selection, select a file to inspect it; images, audio and fonts are supported.

Press **Decrypt**. For M4A files, enter the game key to restore the original bytes, or choose **Reconstruct Header** to recover audio with a reconstructed container header.

## Encryption

Encryption needs assets in the right directory structure:

-   To encrypt an archive, its path must include an Audio/Graphics/Fonts/Data directory.
-   To encrypt assets, open an MV `www` folder or an MZ game folder containing `img` or `audio`.

After importing assets, the program enters encryption state and shows an `Encrypt` button in the bottom-left corner.

Encryption requires an output directory and an output engine. Type the directory in or pick it with the `Select Output Directory` button, and choose the engine from the drop-down.

Asset encryption also needs a key: type it in if you know it, or recover it from an encrypted PNG or Ogg asset. Use the game key when your only encrypted sample is an M4A.

For archive encryption, available engines are XP, VX and VX Ace.

For asset encryption, available engines are MV and MZ. As in RPG Maker, only images and audio are encrypted; fonts and other game files stay as they are and aren't listed.

### File name encoding

File names are read as UTF-8 by default. Entries whose names aren't valid in the selected encoding are skipped, and a message says how many. Archives of older Japanese games usually need Shift-JIS: pick it in the `Encoding` menu and the archive is read again.

The same menu sets the encoding names are written in when encrypting an archive. An archive name must survive encoding and decoding unchanged. If it changes, choose a different encoding.
