<?php

declare(strict_types=1);

/** @param decimal-int-string $value */
function takes_decimal(string $value): void {}

/** @param non-decimal-int-string $value */
function takes_other(string $value): void {}

/** @param numeric-string $value */
function takes_numeric(string $value): void {}

/** @param array<int, int> $values */
function takes_int_keys(array $values): void {}

/** @param array<non-decimal-int-string, int> $values */
function takes_string_keys(array $values): void {}

/** @param array<int|non-decimal-int-string, int> $values */
function takes_every_key(array $values): void {}

/**
 * @param decimal-int-string $decimal
 * @param non-decimal-int-string $other
 * @param numeric-string $numeric
 */
function values(string $decimal, string $other, string $numeric, string $string, int $int): void
{
    takes_decimal('12');
    takes_decimal('-5');
    takes_decimal($decimal);
    takes_decimal((string) $int);
    takes_decimal('1.5'); // @mago-expect analysis:possibly-invalid-argument
    takes_decimal('012'); // @mago-expect analysis:possibly-invalid-argument
    takes_decimal('-0'); // @mago-expect analysis:possibly-invalid-argument
    takes_decimal('99999999999999999999'); // @mago-expect analysis:possibly-invalid-argument
    takes_decimal($numeric); // @mago-expect analysis:possibly-invalid-argument
    takes_decimal($other); // @mago-expect analysis:possibly-invalid-argument

    takes_other('a');
    takes_other('1.5');
    takes_other($other);
    takes_other(\stdClass::class);
    takes_other('12'); // @mago-expect analysis:possibly-invalid-argument
    takes_other($decimal); // @mago-expect analysis:possibly-invalid-argument
    takes_other($string); // @mago-expect analysis:possibly-invalid-argument

    takes_numeric($decimal);
    takes_numeric($other); // @mago-expect analysis:possibly-invalid-argument

    \Mago\confirm($decimal + 1, 'int');

    if ((string) (int) $string === $string) {
        \Mago\confirm($string, 'decimal-int-string');
    }
}

/**
 * @param decimal-int-string $decimal
 * @param non-decimal-int-string $other
 * @param array<string, int> $strings
 * @param array<array-key, int> $any
 * @param array<decimal-int-string, int> $decimals
 */
function keys(string $decimal, string $other, int $int, array $strings, array $any, array $decimals): void
{
    \Mago\confirm([$decimal => 1], 'non-empty-array<int, int(1)>');
    \Mago\confirm([(string) $int => 1], 'non-empty-array<int, int(1)>');
    \Mago\confirm([$other => 1], 'non-empty-array<non-decimal-int-string, int(1)>');
    \Mago\confirm($decimals, 'array<int, int>');
    \Mago\confirm(array_flip([$decimal]), 'non-empty-array<int, non-negative-int>');

    $written = [];
    $written[(string) $int] = 1;
    takes_int_keys($written);

    foreach ([$other => 1] as $key => $_) {
        takes_other($key);
    }

    takes_int_keys([$decimal => 1]);
    takes_string_keys([$other => 1]);
    takes_string_keys([$decimal => 1]); // @mago-expect analysis:invalid-argument
    takes_string_keys($strings); // @mago-expect analysis:possibly-invalid-argument
    takes_every_key($strings);
    takes_every_key($any);
}

/**
 * @assert decimal-int-string $value
 *
 * @throws \InvalidArgumentException
 */
function assert_decimal(string $value): void
{
    if ((string) (int) $value !== $value) {
        throw new \InvalidArgumentException();
    }
}

/** @throws \InvalidArgumentException */
function asserted(string $value): void
{
    assert_decimal($value);
    \Mago\confirm($value, 'decimal-int-string');
}
