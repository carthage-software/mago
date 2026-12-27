<?php

class DB
{
    public function __invoke(): int
    {
        return 1;
    }

    /** @return array{callback: ChildDB}&array{callback: callable} */
    public static function options(): array
    {
        return ['callback' => new ChildDB()];
    }
}

class ChildDB extends DB {}

/**
 * @param ChildDB&callable $a
 * @param callable&ChildDB $b
 * @param ChildDB&callable(): positive-int $c
 * @param array{a: int, b?: string}&array{a: positive-int, b?: non-empty-string} $shape
 * @param array{a: int, b?: string}&array{a: positive-int, b?: int} $dropped
 */
function f($a, $b, $c, array $shape, array $dropped): void
{
    \Mago\confirm(DB::options()['callback'](), 'int');
    \Mago\confirm($a(), 'int');
    \Mago\confirm($b(), 'int');
    \Mago\confirm($c(), 'positive-int');
    \Mago\confirm($shape, "array{'a': positive-int, 'b'?: non-empty-string}");
    \Mago\confirm($dropped, "array{'a': positive-int}");
}
