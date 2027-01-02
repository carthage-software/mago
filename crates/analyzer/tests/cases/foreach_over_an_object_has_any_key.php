<?php

declare(strict_types=1);

interface ForeachSubject {}

/** @implements IteratorAggregate<list<int>, int> */
final class ForeachSequence implements ForeachSubject, IteratorAggregate
{
    /** @return Iterator<list<int>, int> */
    public function getIterator(): Iterator
    {
        yield [1] => 2;
    }
}

final class ForeachPlainObject
{
    public int $size = 1;
}

/**
 * @mago-expect analysis:generic-object-iteration
 * @mago-expect analysis:mixed-assignment
 */
function keys_of_an_object(object $subject): void
{
    foreach ($subject as $key => $_) {
        \Mago\confirm($key, 'mixed');
    }
}

/**
 * @mago-expect analysis:non-iterable-object-iteration
 * @mago-expect analysis:mixed-assignment
 */
function keys_of_an_interface(ForeachSubject $subject): void
{
    foreach ($subject as $key => $_) {
        \Mago\confirm($key, 'mixed');
    }
}

/**
 * @mago-expect analysis:non-iterable-object-iteration
 */
function keys_of_a_plain_object(ForeachPlainObject $subject): void
{
    foreach ($subject as $key => $_) {
        \Mago\confirm($key, 'string');
    }
}
