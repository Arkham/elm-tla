module Highlight exposing (Language(..), highlight)

import Html exposing (Html, span, text)
import Html.Attributes exposing (class)
import Set exposing (Set)


type Language
    = ElmLang
    | TlaLang


type Position
    = LineStart
    | Inline


type Escape
    = Normal
    | Escaped


highlight : Language -> String -> List (Html msg)
highlight lang src =
    case lang of
        ElmLang ->
            scanElm LineStart src [] |> List.reverse

        TlaLang ->
            scanTla src [] |> List.reverse


tok : String -> String -> Html msg
tok cls content =
    span [ class cls ] [ text content ]


elmKeywords : Set String
elmKeywords =
    Set.fromList
        [ "module"
        , "exposing"
        , "import"
        , "as"
        , "type"
        , "alias"
        , "case"
        , "of"
        , "let"
        , "in"
        , "if"
        , "then"
        , "else"
        , "port"
        ]


tlaKeywords : Set String
tlaKeywords =
    Set.fromList
        [ "MODULE"
        , "VARIABLE"
        , "VARIABLES"
        , "EXTENDS"
        , "CONSTANT"
        , "CONSTANTS"
        , "IF"
        , "THEN"
        , "ELSE"
        , "CASE"
        , "OTHER"
        , "LET"
        , "IN"
        , "UNCHANGED"
        ]


scanElm : Position -> String -> List (Html msg) -> List (Html msg)
scanElm pos src acc =
    case String.uncons src of
        Nothing ->
            acc

        Just ( ch, rest ) ->
            if String.startsWith "--" src then
                let
                    ( comment, after ) =
                        takeUntilNewline src
                in
                scanElm Inline after (tok "tok-comment" comment :: acc)

            else if ch == '"' then
                let
                    ( lit, after ) =
                        takeQuoted src
                in
                scanElm Inline after (tok "tok-str" lit :: acc)

            else if ch == '\n' then
                scanElm LineStart rest (text "\n" :: acc)

            else if ch == ' ' || ch == '\t' then
                let
                    ( ws, after ) =
                        takeWhile (\c -> c == ' ' || c == '\t') src
                in
                scanElm Inline after (text ws :: acc)

            else if Char.isUpper ch then
                let
                    ( word, after ) =
                        takeWhile isIdentChar src
                in
                scanElm Inline after (tok "tok-type" word :: acc)

            else if Char.isLower ch || ch == '_' then
                let
                    ( word, after ) =
                        takeWhile isIdentChar src

                    node =
                        if Set.member word elmKeywords then
                            tok "tok-kw" word

                        else
                            case pos of
                                LineStart ->
                                    if word == "_" then
                                        text word

                                    else
                                        tok "tok-fn" word

                                Inline ->
                                    text word
                in
                scanElm Inline after (node :: acc)

            else if Char.isDigit ch then
                let
                    ( num, after ) =
                        takeWhile (\c -> Char.isDigit c || c == '.') src
                in
                scanElm Inline after (tok "tok-num" num :: acc)

            else
                case matchPrefix [ "|>", "->", "==", "/=", "<=", ">=", "::", "||", "&&", "=", "|", ":", "\\" ] src of
                    Just ( op, after ) ->
                        scanElm Inline after (tok "tok-op" op :: acc)

                    Nothing ->
                        scanElm Inline rest (text (String.fromChar ch) :: acc)


scanTla : String -> List (Html msg) -> List (Html msg)
scanTla src acc =
    case String.uncons src of
        Nothing ->
            acc

        Just ( ch, rest ) ->
            if String.startsWith "\\*" src then
                let
                    ( comment, after ) =
                        takeUntilNewline src
                in
                scanTla after (tok "tok-comment" comment :: acc)

            else if ch == '"' then
                let
                    ( lit, after ) =
                        takeQuoted src
                in
                scanTla after (tok "tok-str" lit :: acc)

            else if ch == '\\' then
                let
                    ( op, after ) =
                        case matchPrefix [ "\\/", "\\notin", "\\in", "\\cup", "\\cap", "\\X", "\\E", "\\A" ] src of
                            Just pair ->
                                pair

                            Nothing ->
                                ( "\\", rest )
                in
                scanTla after (tok "tok-op" op :: acc)

            else if Char.isUpper ch then
                let
                    ( word, after ) =
                        takeWhile isIdentChar src

                    cls =
                        if Set.member word tlaKeywords then
                            "tok-kw"

                        else
                            "tok-type"
                in
                scanTla after (tok cls word :: acc)

            else if Char.isLower ch || ch == '_' then
                let
                    ( word, after ) =
                        takeWhile isIdentChar src
                in
                scanTla after (text word :: acc)

            else if Char.isDigit ch then
                let
                    ( num, after ) =
                        takeWhile Char.isDigit src
                in
                scanTla after (tok "tok-num" num :: acc)

            else
                case matchPrefix [ "/\\", "==", "<<", ">>", "|->", "->" ] src of
                    Just ( op, after ) ->
                        scanTla after (tok "tok-op" op :: acc)

                    Nothing ->
                        scanTla rest (text (String.fromChar ch) :: acc)


isIdentChar : Char -> Bool
isIdentChar c =
    Char.isAlphaNum c || c == '_'


takeUntilNewline : String -> ( String, String )
takeUntilNewline src =
    takeWhile (\c -> c /= '\n') src


takeWhile : (Char -> Bool) -> String -> ( String, String )
takeWhile pred src =
    let
        go current =
            case String.uncons current of
                Just ( c, rest ) ->
                    if pred c then
                        go rest

                    else
                        splitBefore src current

                Nothing ->
                    ( src, "" )
    in
    go src


takeQuoted : String -> ( String, String )
takeQuoted src =
    let
        go escape current =
            case String.uncons current of
                Nothing ->
                    ( src, "" )

                Just ( c, rest ) ->
                    case escape of
                        Escaped ->
                            go Normal rest

                        Normal ->
                            if c == '\\' then
                                go Escaped rest

                            else if c == '"' then
                                splitBefore src rest

                            else
                                go Normal rest
    in
    go Normal (String.dropLeft 1 src)


{-| Split by the length of the unread suffix, since String.left counts UTF-16 units, not Chars.
-}
splitBefore : String -> String -> ( String, String )
splitBefore src rest =
    ( String.dropRight (String.length rest) src, rest )


matchPrefix : List String -> String -> Maybe ( String, String )
matchPrefix candidates src =
    case candidates of
        [] ->
            Nothing

        p :: ps ->
            if String.startsWith p src then
                Just ( p, String.dropLeft (String.length p) src )

            else
                matchPrefix ps src
