<?php

declare(strict_types=1);

function php_debug_and_zts(): bool
{
    return PHP_DEBUG === true || PHP_ZTS === true;
}

function php_debug_compared_to_int(): bool
{
    return PHP_DEBUG === 1;
}
