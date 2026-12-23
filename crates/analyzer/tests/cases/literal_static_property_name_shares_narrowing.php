<?php
declare(strict_types=1);
final class LiteralStaticPropertyName {
    public static ?DateTime $a = null;
    public static function known(): string {
        self::$a = null;
        self::${"a"} = new DateTime();
        return self::$a->format("c");
    }
    public static function narrowed(): DateTime {
        if (self::${"a"} === null) {
            self::${"a"} = new DateTime();
        }
        return self::$a;
    }
}
