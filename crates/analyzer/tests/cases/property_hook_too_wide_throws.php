<?php

declare(strict_types=1);

final class ReadFailed extends RuntimeException {}

final class Box
{
    public int $value = 0 {
        /** @throws ReadFailed */
        get => $this->value;
    }

    public int $checked = 0 {
        /** @throws ReadFailed */
        get => $this->checked > 0 ? $this->checked : throw new ReadFailed();
    }
}
