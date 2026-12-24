<?php

declare(strict_types=1);

/**
 * @param numeric-string $a
 * @param numeric-string $b
 * @param numeric-string $c
 * @param numeric-string $d
 * @param numeric-string $e
 * @param numeric-string $f
 */
function date_numeric_takes(string $a, string $b, string $c, string $d, string $e, string $f): void
{
    echo $a . $b . $c . $d . $e . $f;
}

/**
 * @param numeric-string $value
 */
function date_numeric_one(string $value): void
{
    echo $value;
}

function date_numeric_calls(DateTimeInterface $date): void
{
    date_numeric_takes(
        (new DateTimeImmutable())->format('Y'),
        date('U'),
        date_format(new DateTime(), 'Ymd'),
        $date->format('His'),
        date('O'),
        gmdate('X'),
    );

    // @mago-expect analysis:possibly-invalid-argument
    date_numeric_one($date->format('D'));
    // @mago-expect analysis:possibly-invalid-argument
    date_numeric_one(date('YO'));
}
