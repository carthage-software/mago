<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param T|false $value
 *
 * @return T
 *
 * @throws InvalidArgumentException
 */
function bool_template_not_false(mixed $value): mixed
{
    if ($value === false) {
        throw new InvalidArgumentException('false');
    }

    return $value;
}

/**
 * @template T
 *
 * @param T|true $value
 *
 * @return T
 *
 * @throws InvalidArgumentException
 */
function bool_template_not_true(mixed $value): mixed
{
    if ($value === true) {
        throw new InvalidArgumentException('true');
    }

    return $value;
}

/**
 * @param true $value
 */
function bool_template_expect_true(bool $value): void
{
    var_dump($value);
}

/**
 * @param false $value
 */
function bool_template_expect_false(bool $value): void
{
    var_dump($value);
}

/**
 * @throws InvalidArgumentException
 */
function bool_given_to_template_or_false_binds_true(bool $flag): void
{
    bool_template_expect_true(bool_template_not_false($flag));
    bool_template_expect_false(bool_template_not_true($flag));
}
