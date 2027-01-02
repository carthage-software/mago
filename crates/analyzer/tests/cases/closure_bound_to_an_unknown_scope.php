<?php

declare(strict_types=1);

final class Greeter
{
    public function greet(): void
    {
        echo 'hello';
    }
}

/** @param class-string $scope */
function bind_to_any_scope(string $scope): ?Closure
{
    return Closure::bind(
        function (): void {
            $this->greet();
        },
        new Greeter(),
        $scope,
    );
}
