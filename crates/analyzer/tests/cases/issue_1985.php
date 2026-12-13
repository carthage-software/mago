<?php

declare(strict_types=1);

namespace Issue1985;

/** @template T */
interface TypeInterface
{
    /** @return T */
    public function assert(mixed $value): mixed;
}

interface A {}

interface B {}

final class First {}

final class Second {}

/**
 * @template TFirst
 * @template TSecond
 *
 * @param TypeInterface<TFirst> $first
 * @param TypeInterface<TSecond> $second
 *
 * @return TypeInterface<TFirst&TSecond>
 */
function intersection(TypeInterface $first, TypeInterface $second): TypeInterface
{
    exit(1);
}

/**
 * @template T
 *
 * @param class-string<T> $classname
 *
 * @return TypeInterface<class-string<T>>
 */
function class_string(string $classname): TypeInterface
{
    exit(1);
}

/** @return class-string<A&B> */
function interfaces(): string
{
    return intersection(class_string(A::class), class_string(B::class))->assert('x');
}

function final_classes(): string
{
    // @mago-expect analysis:never-return
    return intersection(class_string(First::class), class_string(Second::class))->assert('x');
}
