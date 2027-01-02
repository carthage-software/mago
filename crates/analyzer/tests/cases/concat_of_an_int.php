<?php

declare(strict_types=1);

/** @param numeric-string $value */
function concat_of_an_int_numeric(string $value): void {}

/** @param uppercase-string $value */
function concat_of_an_int_upper(string $value): void {}

/** @param lowercase-string $value */
function concat_of_an_int_lower(string $value): void {}

/** @param decimal-int-string $value */
function concat_of_an_int_decimal(string $value): void {}

function concat_of_an_int(int $int): void
{
    concat_of_an_int_numeric($int . '5');
    concat_of_an_int_numeric($int . '.5');
    concat_of_an_int_numeric($int . 'e3');
    concat_of_an_int_upper($int . 'X');
    concat_of_an_int_upper('X' . $int);
    concat_of_an_int_lower($int . 'x');
    concat_of_an_int_decimal($int . '');
    concat_of_an_int_decimal('' . $int);
    concat_of_an_int_decimal(strval($int));
    concat_of_an_int_decimal("$int");
}

function concat_of_an_int_and_text(int $int): void
{
    \Mago\confirm('5' . $int, 'truthy-lowercase-string');
    \Mago\confirm($int . '5 ', 'truthy-numeric-non-decimal-int-string');
    \Mago\confirm($int . '-5', 'truthy-lowercase-string');
    \Mago\confirm($int . '.', 'truthy-numeric-non-decimal-int-string');
    \Mago\confirm($int . $int, 'truthy-lowercase-string');
}
