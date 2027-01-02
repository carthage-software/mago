<?php

declare(strict_types=1);

class PrivateMethodWinsShape
{
    private function area(): int
    {
        return 1;
    }

    private function name(): int
    {
        return 1;
    }

    /**
     * @return array{int, int}
     */
    public static function test(PrivateMethodWinsSquare $square): array
    {
        return [
            $square->area(),
            $square->name(),
        ];
    }
}

final class PrivateMethodWinsSquare extends PrivateMethodWinsShape
{
    // @mago-expect analysis:unused-method
    private function area(): string
    {
        return 'a';
    }

    public function name(): string
    {
        return 'a';
    }
}

function private_method_of_the_calling_class_wins_on_subclass_objects(PrivateMethodWinsSquare $square): string
{
    return $square->name();
}
