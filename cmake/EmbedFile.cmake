# Script mode: writes the bytes of INPUT into the header OUTPUT as the array NAME. `#embed` isn't available everywhere.
file(READ "${INPUT}" content HEX)
string(REGEX REPLACE "([0-9a-f][0-9a-f])" "0x\\1," content "${content}")
file(WRITE "${OUTPUT}" "#pragma once\n\ninline constexpr unsigned char ${NAME}[] = { ${content} };\n")
