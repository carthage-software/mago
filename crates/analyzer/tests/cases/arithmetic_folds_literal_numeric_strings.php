<?php

declare(strict_types=1);

function arithmetic_folds_literal_numeric_strings_takes_int(int $value): int
{
    return $value;
}

/**
 * @return 13.5
 */
function arithmetic_folds_literal_numeric_strings(): float
{
    arithmetic_folds_literal_numeric_strings_takes_int('5' + 1);
    arithmetic_folds_literal_numeric_strings_takes_int('10' / '5');
    arithmetic_folds_literal_numeric_strings_takes_int('5' ** 2);
    arithmetic_folds_literal_numeric_strings_takes_int('10' - '4');

    return '12.5' + 1;
}
