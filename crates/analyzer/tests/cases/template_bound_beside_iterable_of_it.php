<?php

interface TemplateBoundBesideItsIterable
{
    /**
     * @template T of Throwable
     *
     * @param T|iterable<T> $e
     *
     * @return T
     */
    public function first(mixed $e): Throwable;

    /**
     * @template T of object
     *
     * @param class-string<T>|T|string $o
     *
     * @return T
     */
    public function make(string|object $o): object;
}

function template_bound_beside_iterable_of_it_take(LogicException|RuntimeException $x): void
{
    echo $x->getMessage();
}

/**
 * @param RuntimeException|list<LogicException> $list
 * @param RuntimeException|class-string<LogicException> $class
 */
function template_bound_beside_iterable_of_it(TemplateBoundBesideItsIterable $t, mixed $list, mixed $class): void
{
    template_bound_beside_iterable_of_it_take($t->first($list));
    template_bound_beside_iterable_of_it_take($t->make($class));
}
