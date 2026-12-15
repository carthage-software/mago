<?php

declare(strict_types=1);

/** @param numeric-string $value */
function interpolation_takes_numeric(string $value): void
{
    echo $value;
}

/** @param truthy-string&numeric-string $value */
function interpolation_takes_truthy_numeric(string $value): void
{
    echo $value;
}

/**
 * @param numeric-string $numeric
 * @param positive-int $positive
 */
function interpolation_and_concatenation(string $numeric, int $positive): void
{
    interpolation_takes_numeric("$numeric");
    interpolation_takes_numeric('' . $numeric);
    interpolation_takes_truthy_numeric("$positive");
    interpolation_takes_truthy_numeric('' . $positive);

    // @mago-expect analysis:possibly-invalid-argument
    interpolation_takes_numeric($numeric . $numeric);
}
