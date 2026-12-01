module SiteState exposing (Model, Msg(..), SetupTab(..), Shape(..), init, nextShape, shapeName, update)


type Shape
    = Elm
    | Cat
    | Heart
    | Fish


type SetupTab
    = Npm
    | Nix


type alias Model =
    { shape : Shape
    , denied : Maybe Shape
    , setupTab : SetupTab
    }


type Msg
    = StepShape
    | TryElm
    | TryCat
    | TryHeart
    | TryFish
    | ClearDenied
    | ChooseNpm
    | ChooseNix


init : Model
init =
    { shape = Elm
    , denied = Nothing
    , setupTab = Npm
    }


nextShape : Shape -> Shape
nextShape shape =
    case shape of
        Elm ->
            Cat

        Cat ->
            Heart

        Heart ->
            Fish

        Fish ->
            Elm


shapeName : Shape -> String
shapeName shape =
    case shape of
        Elm ->
            "Elm"

        Cat ->
            "Cat"

        Heart ->
            "Heart"

        Fish ->
            "Fish"


update : Msg -> Model -> Model
update msg model =
    case msg of
        StepShape ->
            { model
                | shape = nextShape model.shape
                , denied = Nothing
            }

        TryElm ->
            tryShape Elm model

        TryCat ->
            tryShape Cat model

        TryHeart ->
            tryShape Heart model

        TryFish ->
            tryShape Fish model

        ClearDenied ->
            { model | denied = Nothing }

        ChooseNpm ->
            { model | setupTab = Npm }

        ChooseNix ->
            { model | setupTab = Nix }


tryShape : Shape -> Model -> Model
tryShape target model =
    if target == nextShape model.shape then
        { model
            | shape = target
            , denied = Nothing
        }

    else if target == model.shape then
        model

    else
        { model | denied = Just target }
