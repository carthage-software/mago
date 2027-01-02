<?php

declare(strict_types=1);

/**
 * @param array<array-key, list<int>> $classes
 * @param scalar $scalar
 */
function instantiate_keys(array $classes, mixed $scalar): void
{
    foreach ($classes as $class => $_) {
        $object = new $class(); // @mago-expect analysis:unknown-class-instantiation
        var_dump($object);
    }

    $object = new $scalar(); // @mago-expect analysis:unknown-class-instantiation
    var_dump($object);
}

function instantiate_int(int $class): void
{
    $object = new $class(); // @mago-expect analysis:invalid-class-string-expression,impossible-assignment
    var_dump($object); // @mago-expect analysis:no-value
}
