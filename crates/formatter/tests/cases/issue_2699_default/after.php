<?php

$result = new Service(
    $this->firstDependencyWithAVeryLongName(),
    $this->secondDependencyWithAVeryLongName(),
    $thirdDependency,
)->query(2025)->unwrap();

$result = new Service($this->firstDependencyWithAVeryLongName(), $this->secondDependencyWithAVeryLongName())
    ->query(2025)
    ->unwrap();

final class Factory
{
    public function create(): Result
    {
        return new Service(
            $this->firstDependencyWithAVeryLongName(),
            $this->secondDependencyWithAVeryLongName(),
            $third,
        )->query(2025)->unwrap();
    }
}
