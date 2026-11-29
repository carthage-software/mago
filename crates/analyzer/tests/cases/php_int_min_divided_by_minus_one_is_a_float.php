<?php

declare(strict_types=1);

function php_int_min_divided_by_minus_one(): float
{
    return PHP_INT_MIN / -1;
}

/** @return 0 */
function php_int_min_modulo_minus_one(): int
{
    return PHP_INT_MIN % -1;
}
