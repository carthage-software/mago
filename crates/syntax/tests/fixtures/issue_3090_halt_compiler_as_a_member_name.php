<?php

echo $obj->__halt_compiler, PHP_EOL;
echo $obj?->__halt_compiler;
$obj->__halt_compiler = 1;
$obj->__halt_compiler();
$obj?->__HALT_COMPILER();
$obj->
    // a comment
    __halt_compiler();
$obj-> /* a comment */ __halt_compiler()?>
<?php
echo "$obj->__halt_compiler {$obj->__halt_compiler} {$obj->__halt_compiler()}";

function still_parsed(): void
{
}

__halt_compiler();
<?php this is not PHP anymore "
