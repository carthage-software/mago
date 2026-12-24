<?php

declare(strict_types=1);

function outside(int $depth): string|false
{
    return json_encode(1, 0, 2147483648) . json_encode(1, 0, $depth);
}
