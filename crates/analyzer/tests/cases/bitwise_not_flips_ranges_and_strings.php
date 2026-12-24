<?php

declare(strict_types=1);

/** @param int<-256, -1> $value */
function bitwise_not_takes_negative_byte(int $value): void
{
    echo $value;
}

/** @param int<min, -2> $value */
function bitwise_not_takes_below_minus_one(int $value): void
{
    echo $value;
}

/** @param non-negative-int $value */
function bitwise_not_takes_non_negative(int $value): void
{
    echo $value;
}

/** @param class-string $value */
function bitwise_not_takes_class_string(string $value): void
{
    echo $value;
}

/**
 * @template T of positive-int
 *
 * @param int<0, 255> $byte
 * @param int<min, -1> $negative
 * @param class-string $class
 * @param T $template
 */
function bitwise_not(int $byte, int $negative, string $class, int $template): void
{
    bitwise_not_takes_negative_byte(~$byte);
    bitwise_not_takes_non_negative(~$negative);
    bitwise_not_takes_below_minus_one(~$template);

    // @mago-expect analysis:possibly-invalid-argument
    bitwise_not_takes_class_string(~$class);
}
