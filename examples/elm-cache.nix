# Seed elm-test from the pinned packages. The Elm compiler otherwise needs its registry at startup.
{ lib, pkgs }:
let
  versions =
    manifest:
    let
      app = lib.importJSON manifest;
    in
    app.dependencies.direct
    // app.dependencies.indirect
    // app.test-dependencies.direct
    // app.test-dependencies.indirect;
  packages = versions ./lamp/elm.json // versions ./mochi/elm.json // versions ../site/elm.json;
  hashes = {
    "elm-explorations/test" = "sha256-+n0Im/YbkjcB1v9nhWVE6cZTKyFZusXc/ACL1h69a2A=";
    "elm/browser" = "sha256-I/QUkdMlr8cmSdUSdB+4FzclAUyT5ILSW6szJVVaT1k=";
    "elm/bytes" = "sha256-ki81JuO0MOlH0dLqxZZeTKrmJQE2Sd4vZX1PJYpb3As=";
    "elm/core" = "sha256-bjexHIjImmjRnQx2JfHvOe1wxZ5EPe+V5N6Y1nSMgKc=";
    "elm/file" = "sha256-yFtAJeEsG/Le6eTYU0WerX0fqRcwSt+iryfRFshikuY=";
    "elm/html" = "sha256-c7iF4KPS+XgbHJu8we6awDL1A/XvRqJ9o7phfOu/b9g=";
    "elm/http" = "sha256-YZvCPXdTvBcgFup2QjPdff3tHZGSY8QbWYhcW83RCwE=";
    "elm/json" = "sha256-0GNfMxN+StP8Mj+WuigORdxBr6UQdsU9nwT9ksLPXE4=";
    "elm/random" = "sha256-tLncmdWgZLxgdoTdFYGZIIvOUcBSG36KUVw2XgoRFo0=";
    "elm/svg" = "sha256-E9jJoSlCG+lb912Mw93wXl6vxt9548cxLwQHc8eRjLM=";
    "elm/time" = "sha256-4YvKSHrexnv+QEOjO5ddgVJ6dzI3cFDQQh3YbVA8kG0=";
    "elm/url" = "sha256-hA6dRdipvWSn92Qhod4lGOAsfL6n7ULv04C06HXpaCs=";
    "elm/virtual-dom" = "sha256-m2AuTws+xlJGAX26dnz6c4cGSwZYPIVOaV2YL/pFa/s=";
  };
  unpack =
    name: version:
    let
      archive = pkgs.fetchurl {
        url = "https://codeload.github.com/${name}/tar.gz/refs/tags/${version}";
        hash = hashes.${name};
      };
    in
    ''
      mkdir -p "$packages/${name}/${version}"
      tar xzf ${archive} --strip-components=1 -C "$packages/${name}/${version}"
    '';
in
pkgs.runCommand "elm-tla-example-packages" { } ''
  packages=$out/0.19.2/packages
  ${lib.concatStringsSep "\n" (lib.mapAttrsToList unpack packages)}
  cp ${pkgs.path + "/pkgs/development/compilers/elm/registry.dat"} "$packages/registry.dat"
''
