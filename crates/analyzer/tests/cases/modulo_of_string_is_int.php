<?php

function from_string(string $digits): int
{
    // @mago-expect analysis:invalid-operand
    return $digits % 97;
}

function from_concat(int $int, string $digits): int
{
    // @mago-expect analysis:invalid-operand
    return ($int . $digits) % 97;
}
