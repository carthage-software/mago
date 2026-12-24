<?php

declare(strict_types=1);

/**
 * @param Generator<int, string, never, mixed> $generator
 */
function generator_send_iterate(Generator $generator): void
{
    foreach ($generator as $value) {
        echo $value;
    }
}

/**
 * @param Generator<int, string, int, mixed> $generator
 */
function generator_send_take_int(Generator $generator): void
{
    $generator->send(1);
}

/**
 * @param Generator<int, string, int, mixed> $sends_int
 * @param Generator<int, string, never, mixed> $sends_nothing
 * @param iterable<int, string> $iterable
 */
function generator_send_type_is_contravariant(Generator $sends_int, Generator $sends_nothing, iterable $iterable): void
{
    generator_send_iterate($sends_int);

    if ($iterable instanceof Generator) {
        generator_send_iterate($iterable);
    }

    // @mago-expect analysis:possibly-invalid-argument
    generator_send_take_int($sends_nothing);
}
