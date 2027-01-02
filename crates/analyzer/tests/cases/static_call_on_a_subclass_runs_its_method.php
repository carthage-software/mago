<?php

declare(strict_types=1);

class Shape
{
    private static function label(): int
    {
        return 1;
    }

    // @mago-expect analysis:unused-method
    private static function code(): int
    {
        return 2;
    }

    private function area(): int
    {
        return 3;
    }

    private static function plain(): int
    {
        return 4;
    }

    public static function named(): string
    {
        return Square::label();
    }

    public static function on_object(Square $square): string
    {
        return $square::label();
    }

    public static function with_arrow(Square $square): int
    {
        return $square->label() + $square->area();
    }

    public static function inherited(): int
    {
        return Square::plain();
    }

    public static function hidden(): mixed
    {
        // @mago-expect analysis:invalid-method-access
        return Square::code();
    }
}

class Square extends Shape
{
    public static function label(): string
    {
        return 'square';
    }

    private static function code(): string
    {
        return 'hidden';
    }

    public function area(): string
    {
        return 'area';
    }
}

echo Shape::named(), ' ', Shape::on_object(new Square()), ' ', Shape::with_arrow(new Square()), ' ';
echo Shape::inherited(), "\n";
